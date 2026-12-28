use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::{
    Error, Result,
    document::Document,
    layout::{LayoutConfig, Locator},
    library_cache::Catalog,
};

pub mod card;
mod genre_overlay;
mod series;

const STATE_VERSION: u32 = 1;
const MAX_STATE_BYTES: u64 = 4 * 1024 * 1024;
static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

struct StateBytes {
    bytes: Vec<u8>,
    limit: usize,
    exceeded: bool,
}
impl Write for StateBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.limit.saturating_sub(self.bytes.len()) {
            self.exceeded = true;
            return Err(std::io::Error::other("state file limit"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontlightSettings {
    pub brightness: u8,
    pub warmth: u8,
    /// The brightness the light was last switched off from, to which
    /// [`Self::toggle`] returns; zero when it has not been switched off.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub resume: u8,
}

fn is_zero(level: &u8) -> bool {
    *level == 0
}

impl Default for FrontlightSettings {
    fn default() -> Self {
        Self {
            brightness: 0,
            warmth: 4,
            resume: 0,
        }
    }
}

impl FrontlightSettings {
    /// The brightness a light that has never been on is switched on at.
    const FIRST_ON: u8 = 5;

    pub fn validate(self) -> Result<()> {
        if self.brightness > 10 || self.warmth > 9 || self.resume > 10 {
            return Err(Error::Document("invalid frontlight settings".into()));
        }
        Ok(())
    }
    /// Sets the brightness, remembering the level a lit light is put out at.
    pub fn set_brightness(&mut self, brightness: u8) {
        if brightness == 0 && self.brightness != 0 {
            self.resume = self.brightness;
        }
        self.brightness = brightness;
    }
    /// Puts a lit light out, and an unlit one back on as bright as it was.
    pub fn toggle(&mut self) {
        self.set_brightness(match (self.brightness, self.resume) {
            (0, 0) => Self::FIRST_ON,
            (0, resume) => resume,
            _ => 0,
        });
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bookmark {
    pub location: Locator,
    pub label: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BookState {
    pub position: Locator,
    pub bookmarks: Vec<Bookmark>,
    pub last_opened: u64,
    /// Last estimate from the open document. Old bookmarks and synced locators
    /// do not imply a chapter count and can be shown without an estimate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clippings: Vec<crate::clipping::Clipping>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typography: Option<BookTypography>,
    /// Where the book stood when it last agreed with the sync server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced: Option<Synced>,
}

/// The reading position and the server's record of it at the last sync.
/// A different position since means this reader has moved; a different
/// record written by another device means that one has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Synced {
    pub position: Locator,
    /// The device that wrote the server's record, and when.
    pub device_id: String,
    pub timestamp: u64,
}

/// What automatic sync does when this reader and another device have both
/// moved since they last agreed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncConflict {
    #[default]
    Ask,
    /// Go to the other device's position.
    Remote,
    /// Keep this reader's position and upload it.
    Local,
}
impl SyncConflict {
    pub fn next(self) -> Self {
        match self {
            Self::Ask => Self::Remote,
            Self::Remote => Self::Local,
            Self::Local => Self::Ask,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Remote => "take the other",
            Self::Local => "keep this one",
        }
    }
}

/// Book preferences exclude physical viewport dimensions and device rotation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookTypography {
    pub margin: u32,
    #[serde(deserialize_with = "crate::deserialize_f32")]
    pub font_size: f32,
    #[serde(deserialize_with = "crate::deserialize_f32")]
    pub line_height: f32,
    pub hyphenation: crate::layout::Hyphenation,
    pub text_raster: crate::display::TextRaster,
}

impl BookTypography {
    pub fn current(state: &ReaderState) -> Self {
        Self {
            margin: state.layout.margin,
            font_size: state.layout.font_size,
            line_height: state.layout.line_height,
            hyphenation: state.layout.hyphenation,
            text_raster: state.text_raster,
        }
    }

    pub fn layout(self, viewport: LayoutConfig) -> LayoutConfig {
        LayoutConfig {
            margin: self.margin,
            font_size: self.font_size,
            line_height: self.line_height,
            hyphenation: self.hyphenation,
            ..viewport
        }
    }

    pub fn apply(self, state: &mut ReaderState) {
        state.layout = self.layout(state.layout);
        state.text_raster = self.text_raster;
    }

    fn validate(self) -> Result<()> {
        // Stored preferences may belong to a different viewport; validate their
        // absolute bounds here and the actual reading area when opening a book.
        self.layout(LayoutConfig {
            width: 2048,
            height: 2048,
            ..Default::default()
        })
        .validate()?;
        self.text_raster.validate()
    }
}

/// Choices offered for [`ReaderState::full_refresh_interval`].
pub const FULL_REFRESH_INTERVALS: [u8; 5] = [5, 10, 20, 50, 100];
fn default_full_refresh_interval() -> u8 {
    20
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleSleep {
    Off,
    FiveMinutes,
    #[default]
    TenMinutes,
    ThirtyMinutes,
    SixtyMinutes,
}
impl IdleSleep {
    pub const fn minutes(self) -> u64 {
        match self {
            Self::Off => 0,
            Self::FiveMinutes => 5,
            Self::TenMinutes => 10,
            Self::ThirtyMinutes => 30,
            Self::SixtyMinutes => 60,
        }
    }
}

/// What a touch gesture does while a page is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureAction {
    Nothing,
    Brighter,
    Dimmer,
    Warmer,
    Cooler,
    /// Switches the light off, or back on as bright as it was.
    Light,
    /// Exchanges black and white on the page and in menus.
    Invert,
    /// Opens the frontlight controls; Back returns to the page.
    Frontlight,
    Bookmark,
    Menu,
}
impl GestureAction {
    pub const ALL: [Self; 10] = [
        Self::Nothing,
        Self::Brighter,
        Self::Dimmer,
        Self::Warmer,
        Self::Cooler,
        Self::Light,
        Self::Invert,
        Self::Frontlight,
        Self::Bookmark,
        Self::Menu,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Brighter => "brighter",
            Self::Dimmer => "dimmer",
            Self::Warmer => "warmer",
            Self::Cooler => "cooler",
            Self::Light => "light on/off",
            Self::Invert => "invert colors",
            Self::Frontlight => "frontlight",
            Self::Bookmark => "bookmark",
            Self::Menu => "menu",
        }
    }
}

/// The reading controls that are not page turns, and their actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredGestures", into = "StoredGestures")]
pub struct Gestures {
    pub swipe_up: GestureAction,
    pub swipe_down: GestureAction,
    pub hold: GestureAction,
    /// Moving a device's two-position switch either way.
    pub switch: GestureAction,
}
fn switch_action() -> GestureAction {
    GestureAction::Light
}
impl Default for Gestures {
    fn default() -> Self {
        Self {
            swipe_up: GestureAction::Nothing,
            swipe_down: GestureAction::Nothing,
            hold: GestureAction::Frontlight,
            switch: switch_action(),
        }
    }
}

// Keep the original four JSON keys readable by earlier firmware. The marker
// distinguishes the old default pair from a deliberate new assignment.
// Explicit fields avoid buffering a flattened map on the device.
#[derive(Serialize, Deserialize)]
struct StoredGestures {
    swipe_up: GestureAction,
    swipe_down: GestureAction,
    hold: GestureAction,
    #[serde(default = "switch_action")]
    switch: GestureAction,
    #[serde(default)]
    edge_brightness: bool,
}

impl From<StoredGestures> for Gestures {
    fn from(saved: StoredGestures) -> Self {
        let mut gestures = Self {
            swipe_up: saved.swipe_up,
            swipe_down: saved.swipe_down,
            hold: saved.hold,
            switch: saved.switch,
        };
        if !saved.edge_brightness
            && saved.swipe_up == GestureAction::Brighter
            && saved.swipe_down == GestureAction::Dimmer
        {
            gestures.swipe_up = GestureAction::Nothing;
            gestures.swipe_down = GestureAction::Nothing;
        }
        gestures
    }
}

impl From<Gestures> for StoredGestures {
    fn from(gestures: Gestures) -> Self {
        Self {
            swipe_up: gestures.swipe_up,
            swipe_down: gestures.swipe_down,
            hold: gestures.hold,
            switch: gestures.switch,
            edge_brightness: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rotation {
    #[default]
    Portrait,
    Clockwise,
    Inverted,
    Counterclockwise,
}
impl Rotation {
    pub fn landscape(self) -> bool {
        matches!(self, Self::Clockwise | Self::Counterclockwise)
    }
}

/// Native portrait Home. An absent preference preserves the 0.3.1 layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeLayout {
    Reading,
    Shelf,
    #[default]
    Classic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeShortcut {
    Books,
    Games,
    Authors,
    Series,
    Genres,
    Folders,
    Catalog,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomePreferences {
    pub layout: HomeLayout,
    pub cover: bool,
    pub long_title: bool,
    pub shortcuts: [HomeShortcut; 2],
}

impl Default for HomePreferences {
    fn default() -> Self {
        Self {
            layout: HomeLayout::Classic,
            cover: true,
            long_title: true,
            shortcuts: [HomeShortcut::Books, HomeShortcut::Games],
        }
    }
}

impl HomePreferences {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReaderState {
    pub version: u32,
    /// A missing preference keeps the frontend default, including on pre-language cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_language: Option<crate::ui::Language>,
    #[serde(default, skip_serializing_if = "HomePreferences::is_default")]
    pub home: HomePreferences,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dictionary_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_bindings: Option<crate::remote::SavedBindings>,
    /// The chosen font family; none selects the frontend's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    pub layout: LayoutConfig,
    #[serde(default)]
    pub text_raster: crate::display::TextRaster,
    #[serde(default)]
    pub frontlight: FrontlightSettings,
    #[serde(default)]
    pub idle_sleep: IdleSleep,
    #[serde(default)]
    pub rotation: Rotation,
    #[serde(default)]
    pub gestures: Gestures,
    /// Looks for a firmware update when the network comes up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check_updates: bool,
    /// Shows white on black: every view is drawn with its levels reversed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inverted: bool,
    /// Exchanges the directions of a device's two page buttons.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swap_page_buttons: bool,
    /// Exchanges the two page buttons while they move a menu selection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swap_menu_buttons: bool,
    /// Exchanges reading positions with the sync server when a book opens
    /// and before the reader sleeps.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sync_automatically: bool,
    #[serde(default)]
    pub sync_conflict: SyncConflict,
    /// Display updates between full e-paper refreshes that clear residue.
    #[serde(default = "default_full_refresh_interval")]
    pub full_refresh_interval: u8,
    pub books: BTreeMap<String, BookState>,
}

impl Default for ReaderState {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            ui_language: None,
            home: HomePreferences::default(),
            dictionary_name: None,
            remote_bindings: None,
            font_family: None,
            layout: LayoutConfig::default(),
            text_raster: Default::default(),
            frontlight: Default::default(),
            idle_sleep: IdleSleep::default(),
            rotation: Rotation::default(),
            gestures: Gestures::default(),
            check_updates: false,
            inverted: false,
            swap_page_buttons: false,
            swap_menu_buttons: false,
            sync_automatically: false,
            sync_conflict: SyncConflict::default(),
            full_refresh_interval: default_full_refresh_interval(),
            books: BTreeMap::new(),
        }
    }
}

impl ReaderState {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_STATE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_STATE_BYTES {
            return Err(Error::Limit("state file"));
        }
        let state: Self = serde_json::from_slice(&bytes)?;
        if state.version != STATE_VERSION {
            return Err(Error::Document("unsupported state version".into()));
        }
        state.layout.validate()?;
        state.text_raster.validate()?;
        state.frontlight.validate()?;
        state.validate_books()?;
        Ok(state)
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        if self.version != STATE_VERSION {
            return Err(Error::Document("unsupported state version".into()));
        }
        self.layout.validate()?;
        self.text_raster.validate()?;
        self.frontlight.validate()?;
        self.validate_books()?;
        let bytes = self.encode(true)?;
        atomic_write(path.as_ref(), &bytes)
    }

    pub(crate) fn encode(&self, pretty: bool) -> Result<Vec<u8>> {
        let mut output = StateBytes {
            bytes: Vec::new(),
            limit: MAX_STATE_BYTES as usize,
            exceeded: false,
        };
        let result = if pretty {
            serde_json::to_writer_pretty(&mut output, self)
        } else {
            serde_json::to_writer(&mut output, self)
        };
        if output.exceeded {
            return Err(Error::Limit("state file"));
        }
        result?;
        Ok(output.bytes)
    }

    pub fn set_position(&mut self, id: &str, position: Locator, now: u64) {
        let book = self.books.entry(id.into()).or_default();
        if book.position != position {
            book.progress_percent = None;
        }
        book.position = position;
        book.last_opened = now;
    }

    pub fn typography_for(&self, id: &str) -> BookTypography {
        self.books
            .get(id)
            .and_then(|book| book.typography)
            .unwrap_or_else(|| BookTypography::current(self))
    }

    pub(crate) fn validate_books(&self) -> Result<()> {
        if self
            .dictionary_name
            .as_deref()
            .is_some_and(|name| !crate::dictionary::valid_name(name))
        {
            return Err(Error::Document("invalid dictionary preference".into()));
        }
        for (id, book) in &self.books {
            if book.clippings.len() > crate::clipping::MAX_CLIPPINGS_PER_BOOK {
                return Err(Error::Limit("book clippings"));
            }
            for (index, clipping) in book.clippings.iter().enumerate() {
                clipping.validate(id)?;
                if book.clippings[..index]
                    .iter()
                    .any(|prior| prior.range == clipping.range)
                {
                    return Err(Error::Document("duplicate clipping range".into()));
                }
            }
            if let Some(typography) = book.typography {
                typography.validate()?;
            }
        }
        Ok(())
    }

    /// Adds an excerpt without changing the book's reading position or recency.
    /// Repeated capture of the same range and text retains the original timestamp.
    pub fn add_clipping(&mut self, clipping: crate::clipping::Clipping) -> Result<bool> {
        clipping.validate(&clipping.book_id)?;
        self.validate_books()?;
        if let Some(book) = self.books.get(&clipping.book_id) {
            if let Some(existing) = book.clippings.iter().find(|c| c.range == clipping.range) {
                if existing.text != clipping.text {
                    return Err(Error::Document(
                        "clipping text conflicts with saved range".into(),
                    ));
                }
                return Ok(false);
            }
            if book.clippings.len() >= crate::clipping::MAX_CLIPPINGS_PER_BOOK {
                return Err(Error::Limit("book clippings"));
            }
        }
        self.books
            .entry(clipping.book_id.clone())
            .or_default()
            .clippings
            .push(clipping);
        Ok(true)
    }

    /// Updates only the exact excerpt supplied by the caller.
    pub fn set_clipping_highlight(
        &mut self,
        expected: &crate::clipping::Clipping,
        enabled: bool,
    ) -> Result<()> {
        let record = self
            .books
            .get_mut(&expected.book_id)
            .and_then(|book| book.clippings.iter_mut().find(|record| *record == expected))
            .ok_or_else(|| Error::Document("clipping changed or no longer exists".into()))?;
        record.highlighted = enabled;
        Ok(())
    }

    /// Removes only the exact record previously presented for confirmation.
    pub fn remove_clipping(&mut self, expected: &crate::clipping::Clipping) -> Result<()> {
        let book = self
            .books
            .get_mut(&expected.book_id)
            .ok_or_else(|| Error::Document("clipping no longer exists".into()))?;
        let index = book
            .clippings
            .iter()
            .position(|record| record == expected)
            .ok_or_else(|| Error::Document("clipping changed or no longer exists".into()))?;
        book.clippings.remove(index);
        Ok(())
    }

    pub fn toggle_bookmark(&mut self, id: &str, location: Locator, label: String) -> bool {
        let bookmarks = &mut self.books.entry(id.into()).or_default().bookmarks;
        if let Some(index) = bookmarks.iter().position(|b| b.location == location) {
            bookmarks.remove(index);
            false
        } else {
            bookmarks.push(Bookmark { location, label });
            true
        }
    }
}

/// Replaces a file only after the new contents are durable. The destination and
/// temporary file share a directory so rename cannot cross filesystem boundaries.
/// Moves a completed temporary file over `path`. FAT on ESP-IDF cannot
/// rename onto an existing file, so the old file is removed first there; a
/// power loss in between leaves only the temporary file.
pub(crate) fn replace_file(temp: &Path, path: &Path) -> std::io::Result<()> {
    match fs::rename(temp, path) {
        Err(_) if cfg!(target_os = "espidf") && path.exists() => {
            fs::remove_file(path)?;
            fs::rename(temp, path)
        }
        result => result,
    }
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .ok_or_else(|| Error::Document("missing state filename".into()))?
        .to_string_lossy();
    let (temp, mut file) = loop {
        let temp = parent.join(format!(
            ".{name}.{}.{}.tmp",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&temp) {
            Ok(file) => break (temp, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    };
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        replace_file(&temp, path)?;
        // ESP-IDF's FAT layer has no directory handles to synchronize.
        #[cfg(all(unix, not(target_os = "espidf")))]
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result.map_err(Into::into)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryMetadata {
    pub id: String,
    pub title: String,
    pub author: String,
    pub language: String,
    #[serde(default)]
    pub tags: crate::document::BookTags,
}

impl LibraryMetadata {
    pub(crate) fn from_document(metadata: &crate::document::Metadata) -> Self {
        Self {
            id: metadata.id.clone(),
            title: metadata.title.chars().take(256).collect(),
            author: metadata.author.chars().take(256).collect(),
            language: metadata.language.chars().take(32).collect(),
            tags: metadata.tags.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub path: PathBuf,
    pub metadata: LibraryMetadata,
}

impl LibraryEntry {
    /// Apply a query already normalized by [`library_key`].
    pub fn matches_key(&self, query: &str) -> bool {
        let metadata = &self.metadata;
        let contains = |text: &str| library_key(text).contains(query);
        query.is_empty()
            || contains(&metadata.title)
            || contains(&metadata.author)
            || metadata.tags.authors.iter().any(|name| contains(name))
            || metadata
                .tags
                .series
                .iter()
                .any(|series| contains(&series.name))
            || metadata.tags.genres.iter().any(|genre| {
                contains(genre)
                    || contains(crate::genres::russian(genre))
                    || contains(crate::genres::kazakh(genre))
            })
            || contains(&self.path.to_string_lossy())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub entries: Vec<LibraryEntry>,
    pub errors: Vec<String>,
    #[serde(default)]
    pub truncated: bool,
}

/// Cooperative folder scan. Dropping the scanner cancels without publishing partial results.
pub struct LibraryScan {
    root: PathBuf,
    library: Library,
    directories: Vec<fs::ReadDir>,
    card: Option<card::Walk>,
    limit: usize,
    visited: usize,
    done: bool,
    cache: Option<crate::library_cache::Cache>,
    hashing: Option<(PathBuf, crate::document::FileHash)>,
    cache_hits: usize,
    incremental: bool,
    traversal_failed: bool,
}

impl LibraryScan {
    pub(crate) fn scanned_books(&self) -> usize {
        self.library.entries.len()
    }

    pub fn new(root: impl AsRef<Path>, limit: usize) -> Result<Self> {
        if !(1..=4096).contains(&limit) {
            return Err(Error::Limit("library limit"));
        }
        let root = fs::canonicalize(root)?;
        Ok(Self {
            library: Library::default(),
            directories: vec![fs::read_dir(&root)?],
            root,
            card: None,
            limit,
            visited: 0,
            done: false,
            cache: None,
            hashing: None,
            cache_hits: 0,
            incremental: false,
            traversal_failed: false,
        })
    }
    /// Uses a disposable metadata index in the library root. Each book's bytes
    /// are hashed before reuse; timestamps alone never authorize a cache hit.
    pub fn cached(root: impl AsRef<Path>, limit: usize) -> Result<Self> {
        let mut scan = Self::new(root, limit)?;
        let (cache, warning) = crate::library_cache::Cache::open(&scan.root, limit);
        scan.cache = Some(cache);
        scan.card = card::mount(&scan.root).map(card::Walk::new);
        if let Some(warning) = warning {
            scan.library.record_error(warning);
        }
        Ok(scan)
    }
    /// Update the catalog without reading books whose path, size and
    /// modification time still match. New or changed files are hashed, and
    /// FB2 metadata can be read from the description alone. Use [`Self::cached`]
    /// to verify all file contents, including edits that preserve timestamps.
    pub fn refresh(root: impl AsRef<Path>, limit: usize) -> Result<Self> {
        let mut scan = Self::cached(root, limit)?;
        scan.incremental = true;
        Ok(scan)
    }
    pub fn cache_hits(&self) -> usize {
        self.cache_hits
    }

    /// Returns a cached path hint. Opening must hash and parse the file again.
    pub fn resume_hint(&self, state: &ReaderState) -> Option<PathBuf> {
        self.cache.as_ref()?.resume_hint(state)
    }

    /// Keeps only entries encountered before cancellation; the disk cache is unchanged.
    pub fn cancel(mut self) -> Library {
        self.library.truncated = true;
        self.library.entries.sort_by(|a, b| a.path.cmp(&b.path));
        self.library
            .entries
            .sort_by_cached_key(|entry| library_key(&entry.metadata.title));
        self.library
    }

    /// Processes one directory entry or at most 8 KiB of book hashing.
    /// Cache loading, metadata parsing on a miss, and index saving are synchronous.
    pub fn step(&mut self) -> Result<Option<Library>> {
        self.step_for(std::time::Duration::ZERO)
    }

    /// Batch directory entries on refresh or hash reads within the budget.
    /// Yield before starting a new hash. One filesystem call or parse can exceed it.
    pub fn step_for(&mut self, budget: std::time::Duration) -> Result<Option<Library>> {
        if budget.is_zero() || !self.incremental || self.hashing.is_some() {
            return self.step_once(budget);
        }
        let start = std::time::Instant::now();
        loop {
            let result = self.step_once(std::time::Duration::ZERO)?;
            if result.is_some() || self.hashing.is_some() || start.elapsed() >= budget {
                return Ok(result);
            }
        }
    }

    fn step_once(&mut self, budget: std::time::Duration) -> Result<Option<Library>> {
        if self.done {
            return Err(Error::Document("library scan already completed".into()));
        }
        if let Some((path, hashing)) = &mut self.hashing {
            match hashing.step_for(budget) {
                Ok(Some(mut file)) => {
                    let (path, _) = self.hashing.take().unwrap();
                    let stamp = file.stamp(&path);
                    let cache = self.cache.as_mut().expect("hashing a cached scan");
                    if let Some((metadata, catalog)) = cache.get(&path, file.id(), self.incremental)
                    {
                        cache.remember(&path, stamp, catalog);
                        self.cache_hits += 1;
                        self.library.entries.push(LibraryEntry { path, metadata });
                    } else if self.incremental
                        && let Some(metadata) = file.preview(&path)
                    {
                        cache.remember(&path, stamp, Catalog::Preview);
                        self.library.entries.push(LibraryEntry { path, metadata });
                    } else {
                        cache.remember(&path, stamp, Catalog::Full);
                        let result = Document::from_identified(&path, file);
                        self.record_book(path, result);
                    }
                }
                Ok(None) => (),
                Err(error) => {
                    self.library
                        .record_error(format!("{}: {error}", path.display()));
                    self.hashing = None;
                }
            }
            return Ok(None);
        }
        // Prioritize the user's FolioInk books. On Picco, continue the same
        // cancellable scan with read-only books elsewhere on the card.
        if self.directories.is_empty()
            && !self.library.truncated
            && let Some(walk) = self.card.as_mut()
        {
            match walk.step() {
                Ok(card::Step::Book(entry)) => self.scan_book(entry.path(), &entry),
                Ok(card::Step::Limit) => self.library.truncated = true,
                Ok(card::Step::Done) => self.card = None,
                Ok(card::Step::Skip | card::Step::Folder(_)) => (),
                Err(error) => self.record_traversal_error(format!("SD: {error}")),
            }
            return Ok(None);
        }
        if self.directories.is_empty() || self.library.truncated {
            self.directories.clear();
            self.card = None;
            self.done = true;
            // Stable title sorting retains path order for equivalent titles.
            self.library.entries.sort_by(|a, b| a.path.cmp(&b.path));
            self.library
                .entries
                .sort_by_cached_key(|entry| library_key(&entry.metadata.title));
            if !self.library.truncated
                && !self.traversal_failed
                && let Some(cache) = &self.cache
                && let Err(error) = cache.save(&self.library.entries)
            {
                self.library
                    .record_error(format!("library cache save failed: {error}"));
            }
            self.library.apply_catalog_metadata(&self.root);
            return Ok(Some(std::mem::take(&mut self.library)));
        }
        let Some(entry) = self.directories.last_mut().unwrap().next() else {
            self.directories.pop();
            return Ok(None);
        };
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                self.visited += 1;
                if self.visited >= 16_384 {
                    self.library.truncated = true;
                }
                self.record_traversal_error(format!("directory entry: {error}"));
                return Ok(None);
            }
        };
        if self.cache.is_some()
            && entry.file_name().to_str().is_some_and(|name| {
                name == ".folioink-library-cache.json"
                    || name.starts_with("..folioink-library-cache.json.")
            })
        {
            return Ok(None);
        }
        if self.visited >= 16_384 {
            self.library.truncated = true;
            return Ok(None);
        }
        self.visited += 1;
        let path = entry.path();
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(error) => {
                self.record_traversal_error(format!("{}: {error}", path.display()));
                return Ok(None);
            }
        };
        if kind.is_symlink() {
            return Ok(None);
        }
        if kind.is_dir() {
            if self.directories.len() >= 17 {
                self.record_traversal_error(format!(
                    "directory depth exceeded: {}",
                    path.display()
                ));
            } else {
                match fs::read_dir(&path) {
                    Ok(directory) => self.directories.push(directory),
                    Err(error) => {
                        self.record_traversal_error(format!("{}: {error}", path.display()))
                    }
                }
            }
        } else if kind.is_file() && crate::document::is_book(&path) {
            self.scan_book(path, &entry);
        }
        Ok(None)
    }
    fn scan_book(&mut self, path: PathBuf, entry: &fs::DirEntry) {
        if self.library.entries.len() >= self.limit {
            self.library.truncated = true;
            return;
        }
        if let Some(cache) = &self.cache {
            if self.incremental
                && let Some(metadata) = cache.unchanged(&path, entry)
            {
                self.cache_hits += 1;
                self.library.entries.push(LibraryEntry { path, metadata });
                return;
            }
            match File::open(&path) {
                Ok(file) => self.hashing = Some((path, crate::document::FileHash::new(file))),
                Err(error) => self
                    .library
                    .record_error(format!("{}: {error}", path.display())),
            }
        } else {
            self.read_book(path);
        }
    }
    fn record_traversal_error(&mut self, error: String) {
        self.traversal_failed = true;
        self.library.record_error(error);
    }
    fn read_book(&mut self, path: PathBuf) {
        let result = Document::open(&path);
        self.record_book(path, result);
    }
    fn record_book(&mut self, path: PathBuf, result: Result<Document>) {
        match result {
            Ok(document) => self.library.entries.push(LibraryEntry {
                path,
                metadata: LibraryMetadata::from_document(&document.metadata),
            }),
            Err(error) => self
                .library
                .record_error(format!("{}: {error}", path.display())),
        }
    }
}

impl Library {
    // Keep imports and cross-book inferences out of the raw metadata cache.
    // They can change even when every book in the snapshot is a cache hit.
    fn apply_catalog_metadata(&mut self, root: &Path) {
        genre_overlay::apply(root, self);
        series::apply(&mut self.entries);
    }

    /// Loads cached metadata without traversing the library or hashing books.
    /// Entries remain hints until the selected file is opened and checked.
    pub fn load_cached(root: impl AsRef<Path>, limit: usize) -> Result<Self> {
        if !(1..=4096).contains(&limit) {
            return Err(Error::Limit("library limit"));
        }
        let root = fs::canonicalize(root)?;
        let (cache, warning) = crate::library_cache::Cache::open(&root, limit);
        let mut library = cache.into_snapshot();
        if let Some(warning) = warning {
            library.record_error(warning);
        }
        library.apply_catalog_metadata(&root);
        Ok(library)
    }
    pub fn scan(root: impl AsRef<Path>) -> Result<Self> {
        Self::scan_with_limit(root, 4096)
    }

    pub fn scan_with_limit(root: impl AsRef<Path>, limit: usize) -> Result<Self> {
        let mut scan = LibraryScan::new(root, limit)?;
        loop {
            if let Some(library) = scan.step()? {
                return Ok(library);
            }
        }
    }
    pub fn scan_cached(root: impl AsRef<Path>, limit: usize) -> Result<Self> {
        let mut scan = LibraryScan::cached(root, limit)?;
        loop {
            if let Some(library) = scan.step()? {
                return Ok(library);
            }
        }
    }

    fn record_error(&mut self, error: String) {
        if self.errors.len() < 64 {
            self.errors.push(
                error
                    .chars()
                    .take(512)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect(),
            );
        }
    }

    pub fn search(&self, query: &str) -> Vec<&LibraryEntry> {
        let query = library_key(query);
        self.entries
            .iter()
            .filter(|entry| entry.matches_key(&query))
            .collect()
    }

    pub fn recent<'a>(&'a self, state: &ReaderState) -> Vec<&'a LibraryEntry> {
        let mut entries: Vec<_> = self
            .entries
            .iter()
            .filter(|e| state.books.contains_key(&e.metadata.id))
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(state.books[&entry.metadata.id].last_opened));
        entries
    }
}

/// The form in which library text is searched and ordered. Lowercasing writes
/// a capital sigma as ς at the end of a word and as σ elsewhere; both become
/// σ, so that a piece of a text matches it wherever the piece ends.
pub fn library_key(text: &str) -> String {
    text.nfc()
        .collect::<String>()
        .to_lowercase()
        .nfc()
        .map(|letter| match letter {
            'ς' => 'σ',
            'ё' => 'е',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_output_limit_applies_to_encoded_bytes_at_the_write_boundary() {
        for text in ["", "plain", "é", "\0\"\\\n"] {
            let expected = serde_json::to_vec(text).unwrap();
            for limit in [expected.len() - 1, expected.len()] {
                let mut output = super::StateBytes {
                    bytes: Vec::new(),
                    limit,
                    exceeded: false,
                };
                let result = serde_json::to_writer(&mut output, text);
                assert!(output.bytes.len() <= limit);
                assert_eq!(output.exceeded, limit < expected.len());
                assert_eq!(result.is_err(), limit < expected.len());
                if result.is_ok() {
                    assert_eq!(output.bytes, expected);
                }
            }
        }
    }

    #[test]
    fn bounded_state_encoding_preserves_compact_and_pretty_formats() {
        let mut state = super::ReaderState::default();
        state.toggle_bookmark("book", Default::default(), "é\n\"quoted\"".into());
        assert_eq!(
            state.encode(false).unwrap(),
            serde_json::to_vec(&state).unwrap()
        );
        assert_eq!(
            state.encode(true).unwrap(),
            serde_json::to_vec_pretty(&state).unwrap()
        );
    }

    use super::*;

    #[test]
    fn library_search_matches_canonical_unicode_without_mutating_sources() {
        let library = Library {
            entries: vec![LibraryEntry {
                path: "books/한.txt".into(),
                metadata: LibraryMetadata {
                    id: "unchanged-content-id".into(),
                    title: "A Cafe\u{301} and Ångström".into(),
                    author: "Zoë".into(),
                    language: "en".into(),
                    tags: Default::default(),
                },
            }],
            ..Library::default()
        };
        let original = serde_json::to_vec(&library).unwrap();
        for query in ["CAFÉ", "a\u{30a}ngstro\u{308}m", "ZOE\u{308}", "한.TXT", ""] {
            let found = library.search(query);
            assert_eq!(found.len(), 1, "{query}");
            assert!(std::ptr::eq(found[0], &library.entries[0]));
        }
        for query in ["cafe", "zoe", "missing"] {
            assert!(library.search(query).is_empty(), "{query}");
        }
        assert_eq!(serde_json::to_vec(&library).unwrap(), original);
    }

    #[test]
    fn library_search_retains_compatibility_and_locale_distinctions() {
        let library = Library {
            entries: vec![LibraryEntry {
                path: "books/entry.txt".into(),
                metadata: LibraryMetadata {
                    id: "id".into(),
                    title: "① ﬃ Straße İ".into(),
                    author: String::new(),
                    language: "de".into(),
                    tags: Default::default(),
                },
            }],
            ..Library::default()
        };
        for query in ["①", "ﬃ", "straße", "i\u{307}"] {
            assert_eq!(library.search(query).len(), 1, "{query}");
        }
        for query in ["1", "ffi", "STRASSE", "ı"] {
            assert!(library.search(query).is_empty(), "{query}");
        }
    }

    #[test]
    fn library_search_matches_sigma_wherever_the_query_ends() {
        let titled = |title: &str| Library {
            entries: vec![LibraryEntry {
                path: "books/entry.txt".into(),
                metadata: LibraryMetadata {
                    id: "id".into(),
                    title: title.into(),
                    author: String::new(),
                    language: "el".into(),
                    tags: Default::default(),
                },
            }],
            ..Library::default()
        };
        // Lowercasing writes a capital sigma as ς at the end of a word and
        // as σ elsewhere, so a query that ends inside a word of the title
        // lowercases differently from the title.
        for (title, queries) in [
            ("ΟΔΥΣΣΕΙΑ", ["ΟΔΥ", "ΟΔΥΣ", "ΟΔΥΣΣ", "οδυσ", "οδυς"]),
            ("Οδυσσεύς", ["ΟΔΥΣΣΕΎΣ", "ΟΔΥΣ", "σεύς", "σεύσ", "ΎΣ"]),
            ("aaaΣaa", ["aaaΣ", "AAAΣ", "aaaσ", "Σaa", "aaaς"]),
        ] {
            let library = titled(title);
            for query in queries {
                assert_eq!(library.search(query).len(), 1, "{query} in {title}");
            }
            assert!(library.search("ΟΔΥΖ").is_empty());
        }
    }

    #[test]
    fn persistence_round_trip_and_unknown_version_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reader.json");
        let mut state = ReaderState::load(&path).unwrap();
        let position = Locator {
            chapter: 2,
            block: 3,
            byte: 17,
        };
        state.set_position("book", position, 42);
        assert!(state.toggle_bookmark("book", position, "example".into()));
        state.save(&path).unwrap();
        let saved = ReaderState::load(&path).unwrap();
        assert_eq!(saved.books["book"].position, position);
        assert_eq!(saved.books["book"].bookmarks.len(), 1);
        fs::write(&path, br#"{"version":900,"layout":{"width":480,"height":800,"margin":24,"font_size":24,"line_height":1.35},"books":{}}"#).unwrap();
        assert!(ReaderState::load(&path).is_err());
    }

    #[test]
    fn corrupt_state_is_not_replaced_by_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reader.json");
        fs::write(&path, b"{broken").unwrap();
        assert!(ReaderState::load(&path).is_err());
        assert_eq!(fs::read(path).unwrap(), b"{broken");
    }
}

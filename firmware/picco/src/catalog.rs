use folioink_catalog::{
    BookFormat, Catalog, auth::BasicAuth, browser::Browser, deadline::Limit, foliowake, http,
    search::Search, worker::Worker,
};
use folioink_reader::ui::{CatalogEvent, CatalogIcon, Language, ReaderUi};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub enum Output {
    Feed(Box<folioink_catalog::Catalog>),
    Reading(Box<foliowake::ReaderPage>),
    Fingerprint(Box<pairing::Manifest>),
    Connected(Box<pairing::Profile>),
    Book {
        ready: Box<folioink_reader::download::Ready>,
        budget: folioink_catalog::deadline::Budget,
    },
}
pub type Jobs = Worker<Output>;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum SourceKind {
    #[default]
    Opds,
    FolioWake,
}

enum Action {
    Source {
        url: String,
        configured: bool,
        kind: SourceKind,
    },
    AddSource(SourceKind),
    Read(String),
    Pair,
    Trust,
    Book(String),
    Manage(EditAction),
    #[cfg(target_os = "espidf")]
    Wifi,
    OpenBook(PathBuf),
    Download(BookFormat, String),
    Search(usize),
    Follow(String),
    Next(String),
    Publication(usize),
    Back,
    None,
}
impl Action {
    fn icon(&self) -> CatalogIcon {
        match self {
            Self::Source { .. } => CatalogIcon::Source,
            Self::AddSource(_) | Self::Pair | Self::Trust => CatalogIcon::Add,
            Self::Manage(action) => match action {
                EditAction::Name | EditAction::Address => CatalogIcon::Edit,
                EditAction::Delete
                | EditAction::Confirm
                | EditAction::Forget
                | EditAction::ConfirmForget => CatalogIcon::Delete,
                EditAction::Cancel => CatalogIcon::Back,
                EditAction::Edit(_) => CatalogIcon::Source,
                _ => CatalogIcon::Manage,
            },
            #[cfg(target_os = "espidf")]
            Self::Wifi => CatalogIcon::Wifi,
            Self::OpenBook(_) | Self::Read(_) => CatalogIcon::Open,
            Self::Download(..) => CatalogIcon::Download,
            Self::Search(_) => CatalogIcon::Search,
            Self::Follow(_) | Self::Next(_) => CatalogIcon::Follow,
            Self::Book(_) | Self::Publication(_) => CatalogIcon::Publication,
            Self::Back => CatalogIcon::Back,
            Self::None => CatalogIcon::Info,
        }
    }
}
/// Only small listings are cached. Back reloads an evicted parent by URL.
struct Level {
    source: String,
    feed: Option<folioink_catalog::Catalog>,
    position: usize,
    complete: bool,
}
/// Work the reader is waiting on.
enum Request {
    Enter(Search),
    Discover(String),
    Connect(Box<pairing::Manifest>),
    Read { source: String, last: bool },
    Return(String),
    Download(BookFormat, String),
}
enum Pending {
    Enter,
    Discover,
    Connect,
    Read {
        last: bool,
    },
    Return,
    /// The next page of the listing on screen; nobody is waiting on it.
    More,
    Download,
}
const MAX_LEVELS: usize = 8;
/// Entries in one listing.
const MAX_ENTRIES: usize = 1024;
/// Further pages are fetched while fewer entries than this lie ahead.
const AHEAD: usize = 12;
const HISTORY_BYTES: usize = 256 * 1024;
const FLIBUSTA: &str = "https://flibusta.is/opds";
const SOURCES: &str = "catalog.urls";
const MAX_SOURCE_BYTES: u64 = 16 * 1024;
const MAX_SOURCES: usize = 32;

fn tr<'a>(ui: &ReaderUi, en: &'a str, ru: &'a str, kk: &'a str) -> &'a str {
    ui.language().tr3(ru, en, kk)
}

fn catalog_language(language: Language) -> http::Language {
    match language {
        Language::English => http::Language::English,
        Language::Russian => http::Language::Russian,
        Language::Kazakh => http::Language::Kazakh,
    }
}

// The legacy catalog alone has an authentication and routing configuration.
// Additional public feed URLs contain neither userinfo nor fragments.
fn valid_url(source: &str) -> Result<folioink_catalog::http::Url, String> {
    if source.len() > 4096 || source.chars().any(char::is_control) || source.contains('\\') {
        return Err("Invalid catalog URL".into());
    }
    let url = folioink_catalog::http::Url::parse(source).map_err(|_| "Invalid catalog URL")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() == Some(0)
    {
        return Err("Invalid catalog URL".into());
    }
    Ok(url)
}

/// A saved password and the explicit HTTP opt-in belong to the previous
/// origin. Never retarget either one by editing the address of the profile.
#[cfg(any(target_os = "espidf", test))]
pub(crate) fn update_profile(
    current: &str,
    next: &str,
    username: &mut Zeroizing<String>,
    password: &mut Zeroizing<String>,
    allow_http: &mut bool,
) {
    let origin = |address: &str| valid_url(address).ok().map(|url| url.origin());
    if current != next && !matches!((origin(current),origin(next)), (Some(a),Some(b)) if a==b) {
        *username = Zeroizing::default();
        *password = Zeroizing::default();
        *allow_http = false;
    }
}

#[path = "catalog_connect.rs"]
mod connect;
#[path = "catalog_pairing.rs"]
pub(crate) mod pairing;
#[path = "catalog_profiles.rs"]
mod profiles;
#[path = "catalog_sources.rs"]
mod sources;
use sources::{EditAction, Editor};

pub type TransportFactory =
    Arc<dyn Fn(&[String]) -> io::Result<Box<dyn folioink_catalog::http::Transport>> + Send + Sync>;

pub struct CatalogMenu {
    origins: Vec<String>,
    transport: Option<TransportFactory>,
    source: String,
    profile_kind: SourceKind,
    active_kind: SourceKind,
    adjacent: [Option<String>; 2],
    profiles: profiles::Profiles,
    paired: Option<Arc<pairing::Profile>>,
    fingerprint: Option<Box<pairing::Manifest>>,
    editor: Option<Editor>,
    #[cfg(target_os = "espidf")]
    wifi_requested: bool,
    source_position: usize,
    configured_active: bool,
    directory: PathBuf,
    auth: Option<BasicAuth>,
    browser: Option<Browser>,
    above: Vec<Level>,
    /// The selected entry of the listing, while something else covers it.
    position: usize,
    actions: Vec<Action>,
    wanted: Option<Request>,
    pending: Option<(u64, Pending)>,
    /// The listing has no further pages worth asking for.
    complete: bool,
    // Mixed pages can be visited without a second HTTP request.
    next_page: Option<Box<Catalog>>,
    detail: bool,
    search: Option<usize>,
    download_progress: Option<DownloadProgress>,
}
#[derive(Default)]
struct DownloadCount {
    bytes: AtomicU32,
    checking: AtomicBool,
}
struct Counted<'a, W> {
    output: &'a mut W,
    count: &'a DownloadCount,
}
impl<W: Write> Write for Counted<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.output.write(bytes)?;
        let amount = u32::try_from(written).unwrap_or(u32::MAX);
        let mut old = self.count.bytes.load(Ordering::Relaxed);
        loop {
            match self.count.bytes.compare_exchange_weak(
                old,
                old.saturating_add(amount),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(current) => old = current,
            }
        }
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}
struct DownloadProgress {
    count: Arc<DownloadCount>,
    last: Instant,
    shown: (u32, bool),
}
impl DownloadProgress {
    fn title(&mut self, now: Instant, language: Language) -> Option<String> {
        if now.saturating_duration_since(self.last) < Duration::from_secs(2) {
            return None;
        }
        let checking = self.count.checking.load(Ordering::Acquire);
        let kib = self.count.bytes.load(Ordering::Relaxed) / 1024;
        if self.shown == (kib, checking) {
            return None;
        }
        self.shown = (kib, checking);
        self.last = now;
        Some(if checking {
            language
                .tr3("Проверка книги", "Checking book", "Кітап тексерілуде")
                .into()
        } else {
            if language == Language::Kazakh {
                format!("Жүктелуде · {kib} КиБ")
            } else if language == Language::Russian {
                format!("Загрузка · {kib} КиБ")
            } else {
                format!("Downloading {kib} KiB")
            }
        })
    }
}
impl CatalogMenu {
    pub fn set_transport_factory(&mut self, factory: TransportFactory) {
        self.transport = Some(factory);
    }
    #[cfg(test)]
    pub fn load() -> Result<Option<Self>, String> {
        Self::load_from(Path::new("/sdcard/folioink"))
    }
    /// The file-based configuration, exercised by host tests; the device
    /// reads its settings from internal storage.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn load_from(root: &Path) -> Result<Option<Self>, String> {
        let file = match File::open(root.join("catalog.url")) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("Cannot read catalog configuration".into()),
        };
        let mut bytes = Vec::new();
        file.take(4097)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read catalog configuration")?;
        if bytes.len() > 4096 {
            return Err("Catalog configuration exceeds 4096 bytes".into());
        }
        let source = std::str::from_utf8(&bytes)
            .map_err(|_| "Invalid catalog URL")?
            .trim();
        let (kind, source) = sources::parse_address(source)?;
        let mut origins = Vec::new();
        let mut auth = None;
        match File::open(root.join("catalog-tailnet-origins")) {
            Ok(file) => {
                if !file
                    .metadata()
                    .map_err(|_| "Cannot inspect catalog routes")?
                    .is_file()
                {
                    return Err("Catalog routes must be a regular file".into());
                }
                let mut bytes = Vec::new();
                file.take(8193)
                    .read_to_end(&mut bytes)
                    .map_err(|_| "Cannot read catalog routes")?;
                if bytes.len() > 8192 {
                    return Err("Catalog routes exceed 8192 bytes".into());
                }
                let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid catalog routes")?;
                origins = text
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(_) => return Err("Cannot open catalog routes".into()),
        }
        match File::open(root.join("catalog-auth.json")) {
            Ok(file) => {
                if !file
                    .metadata()
                    .map_err(|_| "Cannot inspect catalog credentials")?
                    .is_file()
                {
                    return Err("Catalog credentials must be a regular file".into());
                }
                let mut bytes = Zeroizing::new(Vec::with_capacity(8193));
                file.take(8193)
                    .read_to_end(&mut bytes)
                    .map_err(|_| "Cannot read catalog credentials")?;
                if bytes.len() > 8192 {
                    return Err("Catalog credentials exceed 8192 bytes".into());
                }
                auth = Some(
                    match kind {
                        SourceKind::Opds => BasicAuth::from_json(&source, &bytes),
                        SourceKind::FolioWake => {
                            #[derive(serde::Deserialize)]
                            #[serde(deny_unknown_fields)]
                            struct Secret {
                                token: Zeroizing<String>,
                            }
                            let secret: Secret = serde_json::from_slice(&bytes)
                                .map_err(|_| "Invalid FolioWake credential JSON")?;
                            BasicAuth::foliowake(&source, &secret.token)
                        }
                    }
                    .map_err(|e| e.to_string())?,
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("Cannot open catalog credentials".into()),
        }
        let mut menu = Self::configured(source, origins, auth, root.to_owned())?;
        menu.profile_kind = kind;
        Ok(Some(menu))
    }
    #[cfg(any(target_os = "espidf", test))]
    pub(crate) fn foliowake_profile(
        source: &str,
        origins: Vec<String>,
        token: &str,
        directory: PathBuf,
    ) -> Result<Self, String> {
        let source = foliowake::normalize(source).map_err(|_| "Invalid FolioWake address")?;
        let auth = (!token.is_empty())
            .then(|| BasicAuth::foliowake(&source, token))
            .transpose()
            .map_err(|_| "FolioWake token requires HTTPS")?;
        let mut menu = Self::configured(source, origins, auth, directory)?;
        menu.profile_kind = SourceKind::FolioWake;
        Ok(menu)
    }
    /// A catalog from settings held by the caller: its address, the origins
    /// reached through the tailnet, optional credentials, and the directory
    /// that receives downloads.
    pub fn configured(
        source: String,
        origins: Vec<String>,
        auth: Option<BasicAuth>,
        directory: PathBuf,
    ) -> Result<Self, String> {
        let mut menu = Self::new(source)?;
        let refs: Vec<_> = origins.iter().map(String::as_str).collect();
        folioink_catalog::routing::Routed::new((), (), &refs)
            .map_err(|_| "Invalid catalog tailnet origins")?;
        menu.origins = origins;
        menu.auth = auth;
        menu.directory = directory;
        Ok(menu)
    }
    pub fn new(source: String) -> Result<Self, String> {
        valid_url(&source)?;
        Ok(Self {
            origins: Vec::new(),
            transport: None,
            source,
            profile_kind: SourceKind::Opds,
            active_kind: SourceKind::Opds,
            adjacent: [None, None],
            profiles: profiles::Profiles::default(),
            paired: None,
            fingerprint: None,
            editor: None,
            #[cfg(target_os = "espidf")]
            wifi_requested: false,
            source_position: 0,
            configured_active: false,
            directory: "/sdcard/folioink".into(),
            auth: None,
            browser: None,
            above: Vec::new(),
            position: 0,
            actions: Vec::new(),
            wanted: None,
            pending: None,
            complete: false,
            next_page: None,
            detail: false,
            search: None,
            download_progress: None,
        })
    }
    /// No configuration is consulted until the user opens the selector.
    pub fn presets(directory: PathBuf) -> Self {
        let mut menu = Self::new(FLIBUSTA.into()).expect("built-in OPDS source");
        menu.source.clear();
        menu.directory = directory;
        menu.configured_active = false;
        menu
    }
    #[cfg(target_os = "espidf")]
    pub fn take_wifi_request(&mut self) -> bool {
        std::mem::take(&mut self.wifi_requested)
    }
    #[cfg(any(target_os = "espidf", test))]
    pub fn uses_tailnet_for(&self, event: CatalogEvent) -> bool {
        if self.origins.is_empty() {
            return false;
        }
        match event {
            CatalogEvent::Open | CatalogEvent::AddSource | CatalogEvent::SetName => false,
            CatalogEvent::Activate(i) if matches!(self.actions.get(i), Some(Action::Next(_))) => {
                self.next_page.is_none()
            }
            CatalogEvent::Activate(i) => matches!(
                self.actions.get(i),
                Some(
                    Action::Source { .. }
                        | Action::Read(_)
                        | Action::Pair
                        | Action::Trust
                        | Action::Book(_)
                        | Action::Download(..)
                        | Action::Follow(_)
                        | Action::Publication(_)
                )
            ),
            CatalogEvent::Chapter(_) | CatalogEvent::Back | CatalogEvent::Search => {
                self.browser.is_some()
            }
        }
    }
    fn fetch(&self, target: Search, worker: &mut Jobs, ui: &ReaderUi) -> io::Result<u64> {
        let connection = self.connection();
        let kind = self.active_kind;
        let language = ui.language();
        worker.submit(Limit::SILENCE, move |_, cancel| {
            let (mut transport, auth) = connection.open()?;
            let mut feed = match kind {
                SourceKind::FolioWake => foliowake::fetch_search(
                    &mut transport,
                    &target,
                    Limit::SILENCE,
                    cancel,
                    auth.as_ref(),
                    catalog_language(language),
                )?,
                SourceKind::Opds => http::fetch_search(
                    &mut http::Localized(transport, catalog_language(language)),
                    &target,
                    Limit::SILENCE,
                    cancel,
                    auth.as_ref(),
                )?,
            };
            if kind == SourceKind::FolioWake && language != Language::English {
                localize_genres(&mut feed, language);
            }
            Ok(Output::Feed(Box::new(feed)))
        })
    }
    fn read_online(&self, source: String, worker: &mut Jobs, ui: &ReaderUi) -> io::Result<u64> {
        let connection = self.connection();
        let language = ui.language();
        worker.submit(Limit::SILENCE, move |_, cancel| {
            let (mut transport, auth) = connection.open()?;
            let page = foliowake::fetch_reader(
                &mut transport,
                &source,
                Limit::SILENCE,
                cancel,
                auth.as_ref(),
                catalog_language(language),
            )?;
            Ok(Output::Reading(Box::new(page)))
        })
    }
    fn download(
        &mut self,
        format: BookFormat,
        source: String,
        worker: &mut Jobs,
        language: http::Language,
    ) -> io::Result<u64> {
        let directory = self.directory.clone();
        let connection = self.connection();
        let count = Arc::new(DownloadCount::default());
        let observed = count.clone();
        let id = worker.submit(Limit::SILENCE, move |budget, cancel| {
            let (transport, auth) = connection.open()?;
            let mut staged = folioink_reader::download::Staged::new(&directory)
                .map_err(std::io::Error::other)?;
            http::download_book(
                &mut http::Localized(transport, language),
                &source,
                format,
                Limit::SILENCE,
                cancel,
                auth.as_ref(),
                &mut Counted {
                    output: &mut staged,
                    count: &count,
                },
            )?;
            budget.check()?;
            count.checking.store(true, Ordering::Release);
            let ready = staged
                .validate_as(format.extension(), || budget.check())
                .map_err(std::io::Error::other)?;
            budget.check()?;
            Ok(Output::Book {
                ready: Box::new(ready),
                budget,
            })
        })?;
        self.download_progress = Some(DownloadProgress {
            count: observed,
            last: Instant::now(),
            shown: (0, false),
        });
        Ok(id)
    }
    /// Asks for something the reader then waits on. The view stays in place
    /// under the busy mark; a page being fetched in the background gives way.
    fn want(
        &mut self,
        request: Request,
        worker: &mut Jobs,
        ui: &mut ReaderUi,
    ) -> Result<(), String> {
        if let Some(position) = ui.catalog_position().filter(|_| !self.detail) {
            self.position = position;
        }
        worker.cancel();
        self.pending = None;
        self.next_page = None;
        self.wanted = Some(request);
        if !ui.is_catalog_open() {
            ui.set_catalog_view(tr(ui, "Catalog", "Каталог", "Каталог"), &[])
                .map_err(|e| e.to_string())?;
        }
        ui.set_catalog_busy(true);
        self.dispatch(worker, ui);
        Ok(())
    }
    /// Starts wanted work once the worker is free.
    fn dispatch(&mut self, worker: &mut Jobs, ui: &mut ReaderUi) {
        if worker.is_busy() {
            return;
        }
        let language = catalog_language(ui.language());
        let started = match self.wanted.take() {
            Some(Request::Discover(source)) => {
                let connection = self.connection();
                worker
                    .submit(Limit::SILENCE, move |_, cancel| {
                        let (transport, _) = connection.open()?;
                        pairing::manifest(
                            &mut http::Localized(transport, language),
                            &source,
                            Limit::SILENCE,
                            cancel,
                        )
                        .map(|manifest| Output::Fingerprint(Box::new(manifest)))
                    })
                    .map(|id| (id, Pending::Discover))
            }
            Some(Request::Connect(manifest)) => worker
                .submit(Limit::SILENCE, move |_, cancel| {
                    pairing::connect(&manifest, Limit::SILENCE, cancel, language)
                        .map(|profile| Output::Connected(Box::new(profile)))
                })
                .map(|id| (id, Pending::Connect)),
            Some(Request::Enter(target)) => self
                .fetch(target, worker, ui)
                .map(|id| (id, Pending::Enter)),
            Some(Request::Read { source, last }) => self
                .read_online(source, worker, ui)
                .map(|id| (id, Pending::Read { last })),
            Some(Request::Return(source)) => self
                .fetch(Search::Feed(source), worker, ui)
                .map(|id| (id, Pending::Return)),
            Some(Request::Download(format, source)) => self
                .download(format, source, worker, language)
                .map(|id| (id, Pending::Download)),
            None => return,
        };
        match started {
            Ok(pending) => self.pending = Some(pending),
            Err(error) => {
                ui.set_catalog_busy(false);
                ui.show_error(error.to_string());
            }
        }
    }
    /// Fetches the next page of the listing on screen before it is reached.
    fn fetch_ahead(&mut self, worker: &mut Jobs, ui: &ReaderUi) {
        if self.complete || self.detail || self.pending.is_some() || worker.is_busy() {
            return;
        }
        let (Some(position), Some(browser)) = (ui.catalog_position(), &self.browser) else {
            return;
        };
        if self.actions.len() >= MAX_ENTRIES || position + AHEAD < self.actions.len() {
            return;
        }
        let Some(source) = browser.continuation() else {
            self.complete = true;
            return;
        };
        match self.fetch(Search::Feed(source.to_owned()), worker, ui) {
            Ok(id) => self.pending = Some((id, Pending::More)),
            Err(_) => self.complete = true,
        }
    }
    /// Search, then sections, then books: one list, as far as it is loaded.
    fn rows(&mut self, ui: &ReaderUi) -> Vec<String> {
        let mut rows = Vec::new();
        self.actions.clear();
        let Some(browser) = &self.browser else {
            return rows;
        };
        for (index, link) in browser.searches().enumerate() {
            rows.push(link.title.clone().unwrap_or_else(|| {
                tr(ui, "Search catalog", "Поиск в каталоге", "Каталогтан іздеу").into()
            }));
            self.actions.push(Action::Search(index));
        }
        if self.can_pair(&browser.current().source) {
            rows.push(
                tr(
                    ui,
                    "Connect device\nSave books offline",
                    "Подключить устройство\nСохранять книги на карту",
                    "Құрылғыны байланыстыру\nКітаптарды офлайн сақтау",
                )
                .into(),
            );
            self.actions.push(Action::Pair);
        }
        // A FolioWake detail response is already the book's card. Put the
        // offline action beside Read, rather than behind a second card.
        let folio = self.active_kind == SourceKind::FolioWake;
        let formats = if folio {
            browser
                .publications()
                .flat_map(|p| p.downloads())
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        for destination in browser.destinations().iter().filter(|d| !d.paging) {
            rows.push(match destination.section {
                Some(section) if section != destination.label => {
                    format!("{}\n{section}", destination.label)
                }
                _ => destination.label.to_owned(),
            });
            self.actions.push(
                if self.active_kind == SourceKind::FolioWake
                    && foliowake::reader_request(destination.source)
                {
                    Action::Read(destination.source.to_owned())
                } else if self.active_kind == SourceKind::FolioWake
                    && destination.source.contains("/api/v1/books/")
                {
                    Action::Book(destination.source.to_owned())
                } else {
                    Action::Follow(destination.source.to_owned())
                },
            );
            if folio && destination.source.ends_with("/open") {
                for &(format, source) in &formats {
                    rows.push(format!(
                        "{} · {}",
                        tr(ui, "Save offline", "Сохранить на карту", "Офлайн сақтау"),
                        format.label()
                    ));
                    self.actions.push(Action::Download(format, source.into()));
                }
            }
        }
        for (index, publication) in browser.publications().enumerate().filter(|_| !folio) {
            rows.push(match publication.authors.first() {
                Some(author) => format!("{}\n{author}", publication.title),
                None => publication.title.clone(),
            });
            self.actions.push(Action::Publication(index));
        }
        rows.truncate(2047);
        self.actions.truncate(2047);
        if (self.complete || self.actions.len() >= MAX_ENTRIES)
            && let Some(next) = browser.continuation()
        {
            rows.push(tr(ui, "Next page", "Следующая страница", "Келесі бет").into());
            self.actions.push(Action::Next(next.into()));
        }
        if rows.is_empty() {
            rows.push(tr(ui, "No results", "Ничего не найдено", "Нәтиже жоқ").into());
            self.actions.push(Action::None);
        }
        rows
    }
    fn show(&mut self, ui: &mut ReaderUi) -> Result<(), String> {
        self.detail = false;
        self.adjacent = [None, None];
        self.fingerprint = None;
        self.search = None;
        if self.browser.is_none() {
            return self.sources(ui);
        }
        let rows = self.rows(ui);
        let current = self.browser.as_ref().unwrap().current();
        let title = if self
            .paired
            .as_ref()
            .is_some_and(|p| p.address == current.source)
        {
            tr(
                ui,
                "FolioWake · Connected",
                "FolioWake · Подключено",
                "FolioWake · Қосылды",
            )
        } else {
            &current.title
        };
        ui.set_catalog_view(title, &rows)
            .map_err(|e| e.to_string())?;
        ui.set_catalog_icons(self.actions.iter().map(Action::icon));
        ui.set_catalog_position(self.position);
        Ok(())
    }
    pub fn event(
        &mut self,
        event: CatalogEvent,
        worker: &mut Jobs,
        ui: &mut ReaderUi,
    ) -> Result<(), String> {
        // The view under a download stays as it was; its entries other than
        // the way back do nothing until the book has arrived.
        let downloading = matches!(self.wanted, Some(Request::Download(..)))
            || matches!(self.pending, Some((_, Pending::Download)));
        if downloading
            && let CatalogEvent::Activate(index) = event
            && !matches!(self.actions.get(index), Some(Action::Back))
        {
            return Ok(());
        }
        // Back abandons what was asked for.
        if self.wanted.is_some()
            || matches!(
                self.pending,
                Some((
                    _,
                    Pending::Enter
                        | Pending::Read { .. }
                        | Pending::Return
                        | Pending::Download
                        | Pending::Discover
                        | Pending::Connect
                ))
            )
        {
            worker.cancel();
            self.pending = None;
            self.wanted = None;
            self.download_progress = None;
            ui.set_catalog_busy(false);
            if ui.is_reading_online() {
                return Ok(());
            }
            return self.show(ui);
        }
        match event {
            CatalogEvent::AddSource => self.save_source(false, ui),
            CatalogEvent::SetName => self.save_source(true, ui),
            CatalogEvent::Chapter(next) => {
                if ui.is_reading_online()
                    && let Some(source) = self.adjacent[usize::from(next)].clone()
                {
                    self.want(
                        Request::Read {
                            source,
                            last: !next,
                        },
                        worker,
                        ui,
                    )?;
                }
                Ok(())
            }
            CatalogEvent::Search => {
                let index = self.search.ok_or("No catalog search selected")?;
                let search = self
                    .browser
                    .as_ref()
                    .ok_or("No catalog loaded")?
                    .search(index, ui.query())
                    .map_err(|e| e.to_string())?;
                self.show(ui)?;
                self.want(Request::Enter(search), worker, ui)
            }
            CatalogEvent::Open => {
                worker.cancel();
                self.pending = None;
                self.sources(ui)
            }
            CatalogEvent::Back if self.editor.is_some() => self.editor_back(ui),
            CatalogEvent::Back if self.detail || self.search.is_some() || ui.is_editing() => {
                self.show(ui)
            }
            CatalogEvent::Back => {
                let Some(level) = self.above.last() else {
                    worker.cancel();
                    self.pending = None;
                    if self.browser.is_some() {
                        return self.sources(ui);
                    }
                    ui.close_catalog();
                    return Ok(());
                };
                if level.feed.is_none() {
                    return self.want(Request::Return(level.source.clone()), worker, ui);
                }
                let level = self.above.pop().unwrap();
                // A page still arriving for the listing being left is dropped.
                worker.cancel();
                self.pending = None;
                self.browser = Some(Browser::new(level.feed.unwrap()));
                self.position = level.position;
                self.complete = level.complete;
                self.next_page = None;
                self.show(ui)
            }
            CatalogEvent::Activate(index) => match self.actions.get(index) {
                Some(Action::Source {
                    url,
                    configured,
                    kind,
                }) => {
                    let source = self.start_source(url, *kind, *configured, ui)?;
                    self.paired = source.1;
                    self.configured_active = *configured;
                    self.active_kind = *kind;
                    self.source_position = index;
                    self.want(Request::Enter(Search::Feed(source.0)), worker, ui)
                }
                Some(Action::Pair) => {
                    let Some(current) = self
                        .browser
                        .as_ref()
                        .map(|b| &b.current().source)
                        .filter(|s| self.can_pair(s))
                    else {
                        return Ok(());
                    };
                    self.want(Request::Discover(current.clone()), worker, ui)
                }
                Some(Action::Trust) => {
                    let Some(manifest) = self.fingerprint.take() else {
                        return Ok(());
                    };
                    self.want(Request::Connect(manifest), worker, ui)
                }
                Some(Action::AddSource(kind)) => {
                    self.source_position = index;
                    self.editor = Some(Editor::Add(*kind));
                    match kind {
                        SourceKind::Opds => ui.open_catalog_url("https://"),
                        SourceKind::FolioWake => ui.open_foliowake_url("http://"),
                    }
                    Ok(())
                }
                Some(Action::Read(source)) => self.want(
                    Request::Read {
                        source: source.clone(),
                        last: false,
                    },
                    worker,
                    ui,
                ),
                Some(Action::Manage(action)) => {
                    if self.editor.is_none() {
                        self.source_position = index;
                    }
                    self.manage(action.clone(), ui)
                }
                #[cfg(target_os = "espidf")]
                Some(Action::Wifi) => {
                    self.wifi_requested = true;
                    Ok(())
                }
                Some(Action::OpenBook(path)) => {
                    ui.open_download(path.clone()).map_err(|e| e.to_string())
                }
                Some(Action::Download(format, source)) => {
                    self.want(Request::Download(*format, source.clone()), worker, ui)?;
                    ui.set_catalog_title(tr(
                        ui,
                        "Downloading book",
                        "Загрузка книги",
                        "Кітап жүктелуде",
                    ));
                    Ok(())
                }
                Some(Action::Search(index)) => {
                    self.search = Some(*index);
                    self.position = ui.catalog_position().unwrap_or(self.position);
                    ui.open_catalog_search();
                    Ok(())
                }
                Some(Action::Next(_)) if self.next_page.is_some() => {
                    let feed = self.next_page.take().unwrap();
                    self.position = index;
                    self.enter_feed(*feed, false, ui)
                }
                Some(Action::Book(source) | Action::Follow(source) | Action::Next(source)) => {
                    let source = source.clone();
                    self.want(Request::Enter(Search::Feed(source)), worker, ui)
                }
                Some(Action::Back) => self.show(ui),
                Some(Action::Publication(index)) => {
                    let book = self
                        .browser
                        .as_ref()
                        .unwrap()
                        .publications()
                        .nth(*index)
                        .ok_or("Publication unavailable")?;
                    let mut rows = vec![
                        book.title.clone(),
                        if book.authors.is_empty() {
                            tr(ui, "Author unknown", "Автор не указан", "Авторы белгісіз").into()
                        } else {
                            book.authors.join(", ")
                        },
                    ];
                    let mut actions = vec![Action::None, Action::None];
                    for (format, source) in book.downloads() {
                        rows.push(format!(
                            "{} {}",
                            tr(ui, "Download", "Скачать", "Жүктеу"),
                            format.label()
                        ));
                        actions.push(Action::Download(format, source.to_owned()));
                    }
                    if actions.len() == 2 {
                        rows.push(
                            tr(
                                ui,
                                "Download unavailable",
                                "Нет доступных форматов",
                                "Жүктеу қолжетімсіз",
                            )
                            .into(),
                        );
                        actions.push(Action::None);
                    }
                    rows.push(
                        tr(
                            ui,
                            "Back to catalog",
                            "Вернуться в каталог",
                            "Каталогқа оралу",
                        )
                        .into(),
                    );
                    actions.push(Action::Back);
                    self.position = ui.catalog_position().unwrap_or(self.position);
                    ui.set_catalog_view(tr(ui, "Publication", "О книге", "Басылым"), &rows)
                        .map_err(|e| e.to_string())?;
                    ui.set_catalog_icons(actions.iter().map(Action::icon));
                    // Title and author are informational. Start the keyboard
                    // cursor on the first available download or on Back.
                    ui.set_catalog_position(if matches!(actions[2], Action::Download(..)) {
                        2
                    } else {
                        actions.len() - 1
                    });
                    self.detail = true;
                    self.actions = actions;
                    Ok(())
                }
                _ => Ok(()),
            },
        }
    }
    /// Advances catalog work; true when the screen needs drawing again.
    /// `page_items` is the number of entries on one menu page.
    pub fn poll(&mut self, worker: &mut Jobs, ui: &mut ReaderUi, page_items: usize) -> bool {
        let Some(completion) = worker.poll() else {
            self.dispatch(worker, ui);
            if matches!(self.pending, Some((_, Pending::Download)))
                && ui.is_catalog_open()
                && let Some(title) = self
                    .download_progress
                    .as_mut()
                    .and_then(|p| p.title(Instant::now(), ui.language()))
            {
                ui.set_catalog_title(&title);
                return true;
            }
            self.fetch_ahead(worker, ui);
            return false;
        };
        let pending = match self.pending.take() {
            Some((id, pending)) if id == completion.id => pending,
            // Abandoned work has finished; what replaced it can start.
            other => {
                self.pending = other;
                self.dispatch(worker, ui);
                return false;
            }
        };
        if let Pending::More = pending {
            return self.extend(completion.result, ui, page_items);
        }
        self.download_progress = None;
        ui.set_catalog_busy(false);
        if !ui.is_catalog_open() {
            return true;
        }
        match completion.result {
            Ok(Output::Fingerprint(manifest)) => {
                if let Err(e) = self.show_fingerprint(manifest, ui) {
                    ui.show_error(e);
                }
            }
            Ok(Output::Connected(profile)) => {
                if let Err(e) = self.save_pair(*profile, worker, ui) {
                    let _ = self.show(ui);
                    ui.show_error(e);
                }
            }
            Ok(Output::Reading(page)) => {
                let last = matches!(pending, Pending::Read { last: true });
                let adjacent = [page.prev, page.next];
                if ui
                    .set_online_chapter_with_notes(
                        &page.title,
                        &page.text,
                        adjacent.each_ref().map(Option::is_some),
                        last,
                        page.notes.into_iter().map(|n| (n.start, n.end, n.text)),
                    )
                    .is_err()
                {
                    ui.show_error(
                        tr(
                            ui,
                            "Cannot display this chapter",
                            "Не удалось открыть главу",
                            "Тарауды көрсету мүмкін емес",
                        )
                        .into(),
                    );
                } else {
                    self.adjacent = adjacent;
                    self.actions.clear();
                    self.detail = true;
                }
            }
            Ok(Output::Book { ready, budget }) => {
                let result = budget.check().map_err(|e| e.to_string()).and_then(|()| {
                    ready
                        .publish(|source, destination| {
                            // The pinned ESP-IDF FAT VFS uses f_rename without replacement.
                            #[cfg(target_os = "espidf")]
                            {
                                std::fs::rename(source, destination)
                            }
                            #[cfg(not(target_os = "espidf"))]
                            {
                                std::fs::hard_link(source, destination)
                            }
                        })
                        .map_err(|error| match error {
                            // Names are content hashes: the same book is there.
                            folioink_reader::Error::Io(error)
                                if error.kind() == io::ErrorKind::AlreadyExists =>
                            {
                                tr(
                                    ui,
                                    "Already in the library",
                                    "Книга уже в библиотеке",
                                    "Кітапханада бар",
                                )
                                .to_owned()
                            }
                            error => error.to_string(),
                        })
                });
                match result {
                    Ok(path) => {
                        self.detail = true;
                        self.actions = vec![Action::OpenBook(path), Action::Back];
                        let rows = [
                            tr(ui, "Open book", "Открыть книгу", "Кітапты ашу").to_owned(),
                            tr(
                                ui,
                                "Back to catalog",
                                "Вернуться в каталог",
                                "Каталогқа оралу",
                            )
                            .to_owned(),
                        ];
                        if let Err(error) = ui
                            .set_catalog_view(tr(ui, "Saved", "Книга сохранена", "Сақталды"), &rows)
                            .and_then(|_| {
                                ui.set_catalog_icons(self.actions.iter().map(Action::icon));
                                ui.rescan_after_download()
                            })
                        {
                            ui.show_error(error.to_string());
                        }
                    }
                    Err(error) => {
                        let _ = self.show(ui);
                        ui.show_error(error)
                    }
                }
            }
            Ok(Output::Feed(feed)) => {
                if let Err(error) = self.enter_feed(*feed, matches!(pending, Pending::Return), ui) {
                    ui.show_error(error);
                }
            }
            Err(error) => {
                let paired = self.paired.is_some();
                if !ui.is_reading_online() {
                    let _ = self.show(ui);
                }
                let message = match (&pending, &error) {
                    (Pending::Discover, folioink_catalog::http::Error::Status(401 | 403 | 404)) => {
                        tr(
                            ui,
                            "Update FolioWake for pairing",
                            "Для привязки обновите FolioWake",
                            "Байланыстыру үшін FolioWake жаңартыңыз",
                        )
                    }
                    (Pending::Connect, _) => tr(
                        ui,
                        "Could not pair with FolioWake",
                        "Не удалось подключить устройство",
                        "FolioWake байланысы орнатылмады",
                    ),
                    (_, folioink_catalog::http::Error::Status(401 | 403)) if paired => tr(
                        ui,
                        "Reconnect in Manage catalogs",
                        "Повторите привязку в управлении",
                        "Каталогтарды басқаруда қайта қосыңыз",
                    ),
                    (_, folioink_catalog::http::Error::Io(_)) if paired => tr(
                        ui,
                        "Check Wi-Fi and trusted server",
                        "Проверьте Wi-Fi и ключ сервера",
                        "Wi-Fi мен сенімді серверді тексеріңіз",
                    ),
                    _ => request_error(ui, &error, matches!(pending, Pending::Download)),
                };
                ui.show_error(message.into());
            }
        }
        true
    }

    fn enter_feed(
        &mut self,
        feed: Catalog,
        returning: bool,
        ui: &mut ReaderUi,
    ) -> Result<(), String> {
        self.next_page = None;
        if returning {
            self.position = self.above.pop().map_or(0, |level| level.position);
        } else {
            if let Some(current) = self.browser.take().map(Browser::into_current)
                && current.source != feed.source
            {
                if self.above.len() == MAX_LEVELS {
                    self.above.remove(0);
                }
                self.above.push(Level {
                    source: current.source.clone(),
                    feed: Some(current),
                    position: self.position,
                    complete: self.complete,
                });
                let mut left = HISTORY_BYTES;
                for level in self.above.iter_mut().rev() {
                    if let Some(cached) = &level.feed {
                        let size = cached.estimated_bytes();
                        if size > left {
                            level.feed = None;
                        } else {
                            left -= size;
                        }
                    }
                }
            }
            self.position = 0;
        }
        self.browser = Some(Browser::new(feed));
        self.complete = false;
        self.show(ui)
    }
    /// The visible rows and the footer must always describe the active actions.
    fn extend(
        &mut self,
        result: Result<Output, folioink_catalog::http::Error>,
        ui: &mut ReaderUi,
        _page_items: usize,
    ) -> bool {
        let Some(browser) = &mut self.browser else {
            return false;
        };
        self.complete = match result {
            Ok(Output::Feed(page))
                if page.source != browser.current().source
                    && !appends_in_order(browser.current(), &page) =>
            {
                // Keep the same memory bound as an ordinary append. Over
                // budget, the explicit Next action can fetch the page later.
                self.next_page = browser.can_append(&page).then_some(page);
                true
            }
            Ok(Output::Feed(page)) => !browser.append(*page),
            _ => true,
        };
        // Another view covers the list; it is rebuilt when shown again.
        if ui.catalog_position().is_none() || self.detail {
            return false;
        }
        let before = self.actions.len();
        let placeholder = matches!(self.actions.as_slice(), [Action::None]);
        let rows = self.rows(ui);
        if ui.set_catalog_rows(&rows).is_err() {
            return false;
        }
        ui.set_catalog_icons(self.actions.iter().map(Action::icon));
        // The footer shows the total even when the new rows are off-screen.
        self.actions.len() != before || placeholder
    }
}

fn localize_genres(feed: &mut Catalog, language: Language) {
    // Only touch genre filters, never book titles, author names or search text.
    if feed.source.contains("/api/v1/books?genre=") {
        feed.title = language.genre(&feed.title).to_owned();
    }
    for link in &mut feed.navigation {
        if !link.href.contains("/api/v1/books?genre=") {
            continue;
        }
        if let Some(label) = &mut link.title {
            if let Some((kind, genre)) = label.split_once('\n') {
                *label = format!("{kind}\n{}", language.genre(genre));
            } else if let Some((genre, count)) = label.rsplit_once(" · ") {
                *label = format!("{} · {count}", language.genre(genre));
            }
        }
    }
}

/// Browser merges each category independently. A new navigation link
/// preceding an already visible book would otherwise silently rebind taps.
/// Keep the same category order as Browser::destinations and publications.
fn appends_in_order(current: &Catalog, page: &Catalog) -> bool {
    let grouped_books = current.groups.iter().any(|g| !g.publications.is_empty());
    let books = !current.publications.is_empty() || grouped_books;
    let grouped_links = current.groups.iter().any(|g| !g.links.is_empty());
    let facets = !current.facets.is_empty();
    if !page.navigation.is_empty()
        && (books
            || grouped_links
            || facets
            || current.groups.iter().any(|g| !g.navigation.is_empty()))
    {
        return false;
    }
    if page.groups.iter().any(|g| !g.navigation.is_empty()) && (books || grouped_links || facets) {
        return false;
    }
    if page.groups.iter().any(|g| !g.links.is_empty()) && books {
        return false;
    }
    if !page.publications.is_empty() && grouped_books {
        return false;
    }
    true
}

fn request_error(
    ui: &ReaderUi,
    error: &folioink_catalog::http::Error,
    download: bool,
) -> &'static str {
    use folioink_catalog::http::Error;
    match error {
        Error::Status(401 | 403) => tr(
            ui,
            "Sign-in required",
            "Нужна авторизация",
            "Жүйеге кіру қажет",
        ),
        Error::Status(404) => tr(
            ui,
            "Catalog not found",
            "Каталог не найден",
            "Каталог табылмады",
        ),
        Error::Status(429) => tr(
            ui,
            "Too many requests",
            "Слишком много запросов",
            "Сұрау тым көп",
        ),
        Error::Status(503) => tr(
            ui,
            "Server busy. Retry later",
            "Сервер занят. Повторите позже",
            "Сервер бос емес. Кейін қайталаңыз",
        ),
        Error::Status(_) => tr(
            ui,
            "Catalog request failed",
            "Ошибка сервера каталога",
            "Каталог сұрауы орындалмады",
        ),
        Error::Redirect => tr(
            ui,
            "Invalid redirect",
            "Ошибка перенаправления",
            "Қайта бағыттау жарамсыз",
        ),
        Error::ContentType | Error::Catalog(_) => tr(
            ui,
            "Unsupported format",
            "Неизвестный формат",
            "Пішімге қолдау жоқ",
        ),
        Error::Io(e) if e.kind() == io::ErrorKind::TimedOut => tr(
            ui,
            "Request timed out",
            "Сервер не ответил вовремя",
            "Сұрау уақыты бітті",
        ),
        Error::Io(e) if e.kind() == io::ErrorKind::NotConnected => tr(
            ui,
            "Connect to Wi-Fi",
            "Подключитесь к Wi-Fi",
            "Wi-Fi желісіне қосылыңыз",
        ),
        Error::Io(_) if download => tr(
            ui,
            "Book download failed",
            "Не удалось скачать книгу",
            "Кітап жүктелмеді",
        ),
        Error::Io(_) => tr(
            ui,
            "Check Wi-Fi and URL",
            "Проверьте Wi-Fi и адрес",
            "Wi-Fi мен URL тексеріңіз",
        ),
    }
}

fn request_transport(
    factory: Option<&TransportFactory>,
    origins: &[String],
) -> io::Result<Box<dyn folioink_catalog::http::Transport>> {
    match factory {
        Some(factory) => factory(origins),
        None if origins.is_empty() => Ok(Box::new(crate::network::Transport)),
        None => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "Tailnet catalog transport unavailable",
        )),
    }
}

#[cfg(test)]
#[path = "../../../crates/folioink/tests/support/catalog_network.rs"]
pub(crate) mod test_network;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefetch_preserves_books_and_cursor_when_a_mixed_page_arrives() {
        use serde_json::json;
        for grouped in [false, true] {
            let books=(0..6).map(|i|json!({
                "metadata":{"title":format!("Book {i}")},
                "links":[{"rel":"http://opds-spec.org/acquisition","href":format!("/{i}.epub"),"type":"application/epub+zip"}]
            })).collect::<Vec<_>>();
            let mut current = json!({"metadata":{"title":"First"},"links":[{"rel":"self","href":"/first"},{"rel":"next","href":"/second"}]});
            let mut next =
                json!({"metadata":{"title":"Second"},"links":[{"rel":"self","href":"/second"}]});
            if grouped {
                current["groups"] = json!([{"metadata":{"title":"Group"},"publications":books}]);
                next["publications"] = json!([{"metadata":{"title":"Later book"}}]);
            } else {
                current["publications"] = json!(books);
                next["navigation"] = json!([{"title":"Section","href":"/child"}]);
            }
            let parse = |value: &serde_json::Value, url: &str| {
                Catalog::parse(value.to_string().as_bytes(), url).unwrap()
            };
            let mut menu = CatalogMenu::new("https://example.org/first".into()).unwrap();
            let mut ui = ReaderUi::default();
            let mut jobs = Jobs::default();
            menu.enter_feed(parse(&current, &menu.source), false, &mut ui)
                .unwrap();
            assert_eq!(menu.actions.len(), 6);
            ui.set_catalog_position(3);
            let page = parse(&next, "https://example.org/second");
            assert!(menu.extend(Ok(Output::Feed(Box::new(page))), &mut ui, 6));
            assert_eq!(ui.catalog_position(), Some(3));
            assert_eq!(menu.actions.len(), 7);
            assert!(matches!(menu.actions[6], Action::Next(_)));
            for (i, action) in menu.actions.iter().take(6).enumerate() {
                assert!(matches!(action,Action::Publication(j) if *j==i));
            }
            // A tap on the previously visible fourth book must still open Book 3.
            menu.event(CatalogEvent::Activate(3), &mut jobs, &mut ui)
                .unwrap();
            assert!(
                matches!(&menu.actions[2],Action::Download(BookFormat::Epub,url) if url.ends_with("/3.epub"))
            );
            menu.event(CatalogEvent::Back, &mut jobs, &mut ui).unwrap();
            assert_eq!(ui.catalog_position(), Some(3));
            menu.event(CatalogEvent::Activate(6), &mut jobs, &mut ui)
                .unwrap();
            assert!(!jobs.is_busy());
            assert_eq!(menu.browser.as_ref().unwrap().current().title, "Second");
            menu.event(CatalogEvent::Back, &mut jobs, &mut ui).unwrap();
            assert_eq!(ui.catalog_position(), Some(6));
            assert!(matches!(menu.actions[6], Action::Next(_)));
        }
    }
    #[test]
    fn network_errors_have_distinct_russian_messages_for_feeds_and_downloads() {
        use folioink_catalog::http::Error;
        let mut ui = ReaderUi::default();
        ui.set_language(Language::Russian);
        for (error, expected) in [
            (Error::Status(503), "Сервер занят. Повторите позже"),
            (
                Error::Io(io::ErrorKind::TimedOut.into()),
                "Сервер не ответил вовремя",
            ),
            (
                Error::Io(io::ErrorKind::NotConnected.into()),
                "Подключитесь к Wi-Fi",
            ),
        ] {
            for download in [false, true] {
                assert_eq!(request_error(&ui, &error, download), expected);
            }
        }
    }
    #[test]
    fn profile_url_edit_retains_credentials_only_for_identical_origins() {
        for (url, retain) in [
            ("http://EXAMPLE.org:80/new", true),
            ("https://example.org/new", false),
            ("http://example.org:8080/", false),
            ("http://other.example.org/", false),
            ("", false),
        ] {
            let mut username = Zeroizing::new("reader".to_owned());
            let mut password = Zeroizing::new("temporary".to_owned());
            let mut allow = true;
            update_profile(
                "http://example.org/old",
                url,
                &mut username,
                &mut password,
                &mut allow,
            );
            assert_eq!(
                (!username.is_empty(), !password.is_empty(), allow),
                (retain, retain, retain)
            );
        }
    }
    #[test]
    fn catalog_management_is_local_even_with_private_routing() {
        let root = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::configured(
            "https://example.org/opds".into(),
            vec!["https://example.org".into()],
            None,
            root.path().into(),
        )
        .unwrap();
        let mut ui = ReaderUi::default();
        assert!(!menu.uses_tailnet_for(CatalogEvent::Open));
        menu.sources(&mut ui).unwrap();
        assert!(menu.uses_tailnet_for(CatalogEvent::Activate(0)));
        for event in [
            CatalogEvent::Activate(2),
            CatalogEvent::Activate(3),
            CatalogEvent::Back,
            CatalogEvent::AddSource,
            CatalogEvent::SetName,
        ] {
            assert!(!menu.uses_tailnet_for(event));
        }
    }
    fn finish(menu: &mut CatalogMenu, worker: &mut Jobs, ui: &mut ReaderUi) {
        let deadline = Instant::now() + Duration::from_secs(5);
        // The second round lets a background page start and arrive.
        for _ in 0..2 {
            loop {
                menu.poll(worker, ui, 6);
                if !worker.is_busy() && menu.wanted.is_none() {
                    break;
                }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
    fn enter(menu: &mut CatalogMenu, source: &str, worker: &mut Jobs, ui: &mut ReaderUi) {
        menu.want(Request::Enter(Search::Feed(source.into())), worker, ui)
            .unwrap();
    }
    #[test]
    fn built_in_source_and_editor_are_offline_and_persistent() {
        let root = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::presets(root.path().to_path_buf());
        let mut worker = Jobs::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        assert!(
            matches!(&menu.actions[0],Action::Source{url,configured:false, ..} if url==FLIBUSTA)
        );
        menu.event(CatalogEvent::Activate(1), &mut worker, &mut ui)
            .unwrap();
        assert!(ui.is_editing());
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(ui.is_catalog_open() && !ui.is_editing());
        for _ in 0..2 {
            menu.event(
                CatalogEvent::Activate(menu.actions.len() - 3),
                &mut worker,
                &mut ui,
            )
            .unwrap();
            for c in "books.test/opds".chars() {
                ui.type_char(c);
            }
            ui.submit_search();
            let event = ui.take_catalog_event().unwrap();
            assert_eq!(event, CatalogEvent::AddSource);
            menu.event(event, &mut worker, &mut ui).unwrap();
            assert_eq!(ui.catalog_position(), Some(1));
            assert_eq!(menu.actions.len(), 5);
        }
        assert_eq!(
            std::fs::read_to_string(root.path().join(SOURCES)).unwrap(),
            "https://books.test/opds\n"
        );
        let mut next = CatalogMenu::presets(root.path().to_path_buf());
        next.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(
            matches!(&next.actions[1],Action::Source{url,configured:false, ..} if url=="https://books.test/opds")
        );
        next.event(CatalogEvent::Activate(2), &mut worker, &mut ui)
            .unwrap();
        for c in "login:password@example.com/opds".chars() {
            ui.type_char(c);
        }
        assert!(
            next.event(CatalogEvent::AddSource, &mut worker, &mut ui)
                .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(root.path().join(SOURCES))
                .unwrap()
                .lines()
                .count(),
            1
        );
        assert!(!worker.is_busy());
    }

    #[test]
    fn source_switching_discards_history_and_never_uses_another_sources_credentials() {
        let root = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::new("https://auth.example/start".into()).unwrap();
        menu.directory = root.path().into();
        menu.auth = Some(BasicAuth::new(&menu.source, "reader", "test", false).unwrap());
        menu.set_transport_factory(Arc::new(|_| Ok(Box::new(test_network::Transport))));
        let mut worker = Jobs::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(!menu.configured_active && menu.browser.is_none() && menu.above.is_empty());
        menu.event(CatalogEvent::Activate(1), &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().source, FLIBUSTA);
        assert!(!menu.configured_active);
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert_eq!(ui.catalog_position(), Some(1));
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert!(menu.configured_active);
        assert_eq!(menu.browser.as_ref().unwrap().current().source, menu.source);
    }

    #[test]
    fn a_failed_initial_request_offers_the_source_list_again() {
        let root = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::new("https://example.com/fail".into()).unwrap();
        menu.directory = root.path().into();
        menu.set_transport_factory(Arc::new(|_| Ok(Box::new(test_network::Transport))));
        let mut worker = Jobs::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert!(ui.is_catalog_open() && !ui.is_busy());
        assert!(!menu.configured_active);
        assert!(matches!(
            menu.actions[0],
            Action::Source {
                configured: true,
                ..
            }
        ));
        assert!(matches!(
            menu.actions[1],
            Action::Source {
                configured: false,
                ..
            }
        ));
    }
    #[test]
    fn feed_navigation_details_and_failure_preserve_state() {
        let _loader = CatalogMenu::load;
        let mut menu = CatalogMenu::new("https://example.com/start".into()).unwrap();
        menu.set_transport_factory(Arc::new(|_| Ok(Box::new(test_network::Transport))));
        let mut worker = Worker::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        assert!(ui.is_catalog_open());
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/start");
        // The next page joined the list in the background and ended it.
        assert_eq!(menu.actions.len(), 2);
        assert!(menu.browser.as_ref().unwrap().continuation().is_none() && !ui.is_busy());
        ui.set_catalog_position(1);
        enter(&mut menu, "https://example.com/next", &mut worker, &mut ui);
        // The list stays in place while the reader waits.
        assert!(ui.is_busy() && ui.catalog_position() == Some(1));
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/next");
        assert_eq!(ui.catalog_position(), Some(0));
        // Back needs no request and returns to the entry that was left.
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/start");
        assert_eq!(ui.catalog_position(), Some(1));
        assert_eq!(menu.actions.len(), 2);
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        assert!(menu.detail);
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(!menu.detail);
        enter(&mut menu, "https://example.com/fail", &mut worker, &mut ui);
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/start");
        assert!(ui.is_catalog_open());
    }
    #[test]
    fn credentials_keep_original_origin_across_navigation_and_back() {
        let mut menu = CatalogMenu::new("https://auth.example/start".into()).unwrap();
        menu.set_transport_factory(Arc::new(|_| Ok(Box::new(test_network::Transport))));
        menu.auth = Some(
            BasicAuth::from_json(
                &menu.source,
                br#"{"username":"reader","password":"secret"}"#,
            )
            .unwrap(),
        );
        let mut worker = Worker::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/start");
        enter(
            &mut menu,
            "https://other.example/next",
            &mut worker,
            &mut ui,
        );
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/next");
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(menu.browser.as_ref().unwrap().current().title, "/start");
    }
    #[test]
    fn search_expands_query_and_back_restores_the_source_feed() {
        let mut menu = CatalogMenu::new("https://example.com/searchable".into()).unwrap();
        menu.set_transport_factory(Arc::new(|_| Ok(Box::new(test_network::Transport))));
        let mut worker = Worker::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        assert!(ui.is_editing());
        assert!(
            menu.event(CatalogEvent::Search, &mut worker, &mut ui)
                .is_err()
        );
        assert!(!worker.is_busy());
        for c in "café & snow".chars() {
            ui.type_char(c);
        }
        ui.submit_search();
        let event = ui.take_catalog_event().unwrap();
        menu.event(event, &mut worker, &mut ui).unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(
            menu.browser.as_ref().unwrap().current().source,
            "https://example.com/results?query=caf%C3%A9%20%26%20snow"
        );
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(
            menu.browser.as_ref().unwrap().current().title,
            "/searchable"
        );
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(!ui.is_editing());
        assert!(!worker.is_busy());
        assert!(menu.above.is_empty());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        ui.type_char('x');
        menu.event(CatalogEvent::Search, &mut worker, &mut ui)
            .unwrap();
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        finish(&mut menu, &mut worker, &mut ui);
        assert_eq!(
            menu.browser.as_ref().unwrap().current().title,
            "/searchable"
        );
        assert!(menu.above.is_empty());
    }
    #[test]
    fn cancelling_initial_load_cannot_reopen_closed_menu() {
        let mut menu = CatalogMenu::new("https://example.com/start".into()).unwrap();
        menu.set_transport_factory(Arc::new(|_| Ok(Box::new(test_network::Transport))));
        let mut worker = Worker::default();
        let mut ui = ReaderUi::default();
        menu.event(CatalogEvent::Open, &mut worker, &mut ui)
            .unwrap();
        assert!(!worker.is_busy());
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(ui.is_catalog_open());
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(!ui.is_catalog_open());
        finish(&mut menu, &mut worker, &mut ui);
        assert!(menu.browser.is_none());
        assert!(!ui.is_catalog_open());
        for source in [
            "file:///tmp/feed",
            "https://user:secret@example.com",
            "https://example.com/#fragment",
            "http://example.com:0",
        ] {
            assert!(CatalogMenu::new(source.into()).is_err());
        }
    }
}

#[cfg(test)]
mod download_progress_tests {
    use super::*;

    #[test]
    fn polling_refreshes_visible_progress_and_cancel_discards_it() {
        let mut menu = CatalogMenu::new("http://books.example/feed".into()).unwrap();
        let mut worker = Jobs::default();
        let (send, receive) = std::sync::mpsc::channel::<()>();
        let (started, ready) = std::sync::mpsc::channel();
        let id = worker
            .submit(
                folioink_catalog::deadline::Limit::Until(Instant::now() + Duration::from_secs(10)),
                move |_, _| {
                    started.send(()).unwrap();
                    let _ = receive.recv();
                    Err(io::Error::other("test completion").into())
                },
            )
            .unwrap();
        // Cancellation before entry correctly skips the operation. This test
        // needs an active operation whose completion remains under its control.
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        menu.pending = Some((id, Pending::Download));
        let count = Arc::new(DownloadCount::default());
        count.bytes.store(4096, Ordering::Relaxed);
        menu.download_progress = Some(DownloadProgress {
            count,
            last: Instant::now() - Duration::from_secs(2),
            shown: (0, false),
        });
        let mut ui = ReaderUi::default();
        assert!(!menu.poll(&mut worker, &mut ui, 6));
        ui.set_catalog_view("Publication", &["Download EPUB".into()])
            .unwrap();
        assert!(menu.poll(&mut worker, &mut ui, 6));
        assert!(!menu.poll(&mut worker, &mut ui, 6));
        menu.event(CatalogEvent::Activate(0), &mut worker, &mut ui)
            .unwrap();
        assert!(menu.pending.is_some());
        menu.event(CatalogEvent::Back, &mut worker, &mut ui)
            .unwrap();
        assert!(menu.pending.is_none());
        assert!(menu.download_progress.is_none());
        send.send(()).unwrap();
        assert!(worker.cancel_and_wait(Duration::from_secs(1)));
        assert!(!menu.poll(&mut worker, &mut ui, 6));
        assert!(ui.is_catalog_open() && !ui.is_busy());
        assert!(matches!(menu.actions.first(), Some(Action::Source { .. })));
    }

    #[test]
    fn accepted_partial_writes_are_counted_and_errors_are_preserved() {
        struct Sink {
            bytes: Vec<u8>,
            flushed: bool,
        }
        impl Write for Sink {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if self.bytes.len() >= 4 {
                    return Err(io::ErrorKind::StorageFull.into());
                }
                let n = bytes.len().min(2);
                self.bytes.extend_from_slice(&bytes[..n]);
                Ok(n)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.flushed = true;
                Ok(())
            }
        }
        let count = DownloadCount::default();
        let mut sink = Sink {
            bytes: Vec::new(),
            flushed: false,
        };
        let mut writer = Counted {
            output: &mut sink,
            count: &count,
        };
        assert_eq!(
            writer.write_all(b"abcdef").unwrap_err().kind(),
            io::ErrorKind::StorageFull
        );
        assert_eq!(count.bytes.load(Ordering::Relaxed), 4);
        writer.flush().unwrap();
        assert_eq!(sink.bytes, b"abcd");
        assert!(sink.flushed);
    }

    #[test]
    fn progress_titles_are_throttled_and_validation_has_its_own_phase() {
        let start = Instant::now();
        let count = Arc::new(DownloadCount::default());
        let mut progress = DownloadProgress {
            count: count.clone(),
            last: start,
            shown: (0, false),
        };
        count.bytes.store(4095, Ordering::Relaxed);
        assert!(
            progress
                .title(start + Duration::from_secs(1), Language::English)
                .is_none()
        );
        assert_eq!(
            progress
                .title(start + Duration::from_secs(2), Language::English)
                .as_deref(),
            Some("Downloading 3 KiB")
        );
        count.bytes.store(4096, Ordering::Relaxed);
        assert!(
            progress
                .title(start + Duration::from_secs(3), Language::English)
                .is_none()
        );
        assert_eq!(
            progress
                .title(start + Duration::from_secs(4), Language::English)
                .as_deref(),
            Some("Downloading 4 KiB")
        );
        assert!(
            progress
                .title(start + Duration::from_secs(6), Language::English)
                .is_none()
        );
        count.checking.store(true, Ordering::Release);
        assert_eq!(
            progress
                .title(start + Duration::from_secs(6), Language::English)
                .as_deref(),
            Some("Checking book")
        );
        assert!(
            progress
                .title(start + Duration::from_secs(8), Language::English)
                .is_none()
        );
    }
}

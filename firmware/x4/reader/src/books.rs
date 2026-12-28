//! A fixed-size shelf for the original X4. Storage stays in /folioink/,
//! while book paths are relative to the mounted card. Text offsets count
//! bytes of the displayed UTF-8 stream.
//! The UI owns page breaks and may re-read any range, including a partial rune.
//!
//! TXT reads use the original file. FB2 seeks through a sparse, growing index.
//! Only the selected ZIP entry or EPUB / OPUB chapter is decoded, in bounded
//! batches. Its disposable, versioned cache lives under /folioink/.x4-cache/.
//! EPUB and OPUB positions pack the spine index above a byte offset.
//! Progress and one bookmark per book use alternating /folioink/progress/
//! records. Reader preferences are stored separately in /folioink/settings.bin.
mod archive;
mod cache;
mod epub;
mod fb2;
mod native;
mod opub;
use native::{Format, Native};
mod scan;
use scan::Stats;
#[cfg(target_os = "none")]
#[path = "books/device.rs"]
mod file;
#[cfg(not(target_os = "none"))]
#[path = "books/host.rs"]
mod file;

use file::File;

impl File {
    pub fn fill(&mut self, mut out: &mut [u8]) -> usize {
        let requested = out.len();
        while !out.is_empty() {
            let n = self.read(out);
            if n == 0 {
                break;
            }
            out = &mut out[n..];
        }
        requested - out.len()
    }
}

/// Page reads can end halfway through a UTF-8 scalar. Keep a byte of
/// lookahead so a non-final cache boundary cannot masquerade as EOF.
pub(crate) const WINDOW: usize = 4096;
const LOOKAHEAD: u32 = WINDOW as u32 + 1;
const MAX_FILES: usize = 64;
const NAME_POOL: usize = 6144;
const ROOT: &str = "/sdcard/folioink";
const NONE: u32 = u32::MAX;
const FNV_OFFSET: u64 = 0xcbf29ce484222325;

#[derive(Clone)]
struct Path {
    bytes: [u8; 256],
    len: usize,
}

impl Path {
    const fn root() -> Self {
        let mut path = Self {
            bytes: [0; 256],
            len: 0,
        };
        while path.len < ROOT.len() {
            path.bytes[path.len] = ROOT.as_bytes()[path.len];
            path.len += 1;
        }
        path
    }

    fn push(&mut self, part: &str) -> Option<()> {
        let end = self.len.checked_add(part.len())?;
        if end >= self.bytes.len() || part.as_bytes().contains(&0) {
            return None;
        }
        self.bytes[self.len..end].copy_from_slice(part.as_bytes());
        self.len = end;
        self.bytes[end] = 0;
        Some(())
    }

    fn with(&self, suffix: &str) -> Option<Self> {
        let mut path = self.clone();
        path.push(suffix)?;
        Some(path)
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
}

#[derive(Clone, Copy)]
struct Entry {
    start: u16,
    len: u8,
}

pub struct Books {
    root: Path,
    mount_len: usize,
    stats: Stats,
    ready: bool,
    names: [u8; NAME_POOL],
    entries: [Entry; MAX_FILES],
    count: usize,
    used: usize,
    source: Native,
    mask: u32,
    identity: u64,
    position: u32,
    bookmark: Option<u32>,
    generation: u32,
    length: u32,
    bom: u32,

    index: fb2::Index,
    block: [u8; 1024],
}

impl Books {
    pub const fn new() -> Self {
        Self {
            root: Path::root(),
            mount_len: "/sdcard".len(),
            stats: Stats::new(),
            ready: false,
            names: [0; NAME_POOL],
            entries: [Entry { start: 0, len: 0 }; MAX_FILES],
            count: 0,
            used: 0,
            source: Native::new(),
            mask: u32::MAX,
            identity: 0,
            position: 0,
            bookmark: None,
            generation: 0,
            length: 0,
            bom: 0,

            index: fb2::Index::new(),
            block: [0; 1024],
        }
    }

    #[cfg(not(target_os = "none"))]
    pub fn set_root(&mut self, root: &str) {
        self.clear();
        self.root.len = 0;
        if self.root.push(root.trim_end_matches('/')).is_none() {
            self.root.len = 0;
        }
        self.mount_len = self.root.len;
    }

    /// Mount an isolated simulator volume including its /folioink subtree.
    #[cfg(not(target_os = "none"))]
    pub fn set_card(&mut self, path: &str) {
        self.set_root(path);
        if self.root.len == 0 || self.root.push("/folioink").is_none() {
            self.root.len = 0;
        }
    }

    fn clear(&mut self) {
        self.close();
        self.ready = false;
        self.stats = Stats::new();
        self.used = 0;
        self.count = 0;
    }

    /// Release the VFS descriptor before unmounting the card or sleeping.
    /// Each successful progress write is already synced and closed.
    pub fn close(&mut self) {
        self.source.close();
        self.mask = u32::MAX;
        self.length = 0;
        self.position = 0;
        self.bookmark = None;
        self.generation = 0;
    }

    pub fn unsupported(&self) -> usize {
        self.stats.xtc as usize
    }

    pub fn truncated(&self) -> bool {
        self.stats.cut != 0
    }

    fn mount(&self) -> Path {
        let mut card = self.root.clone();
        card.len = self.mount_len;
        card.bytes[card.len] = 0;
        card
    }

    // Existing /folioink/books/<name> entries use the original bare name
    // for both progress and recent-book IDs. Every new path starts with /.
    fn book_path(&self, name: &str) -> Option<Path> {
        if name.starts_with('/') {
            self.mount().with(name)
        } else {
            self.root.with("/books/")?.with(name)
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    fn name(&self, entry: Entry) -> &str {
        let start = entry.start as usize;
        core::str::from_utf8(&self.names[start..start + entry.len as usize]).unwrap_or_default()
    }

    pub fn title(&self, index: usize) -> &str {
        let Some(entry) = self.entries[..self.count].get(index) else {
            return "";
        };
        let name = basename(self.name(*entry));
        stem(name)
    }

    // Shelf order can change when the card is refreshed. These lightweight
    // references are only for presentation. Reading positions still use the
    // stronger identity (name + size + header) checked when a book is opened.
    pub fn file_key(&self, index: usize) -> u64 {
        self.entries[..self.count]
            .get(index)
            .map_or(0, |entry| hash(FNV_OFFSET, self.name(*entry).as_bytes()))
    }

    pub fn format(&self, index: usize) -> &'static str {
        self.entries[..self.count]
            .get(index)
            .map_or("", |entry| Format::of(self.name(*entry)).label())
    }

    /// Optional fixed-size PBM sidecar. Reject comments, dynamic dimensions,
    /// trailing bytes and short reads. No allocation and no FB2 image decoding.
    pub fn cover(&self, index: usize, pixels: &mut [u8; 768]) -> Option<()> {
        const HEADER: &[u8; 9] = b"P4\n64 96\n";
        if index >= self.count {
            return None;
        }
        let name = self.name(self.entries[index]);
        let mut path = self.book_path(stem(name))?;
        path.push(".pbm")?;
        let mut file = File::open(&path, false)?;
        if file.size()? as usize != HEADER.len() + pixels.len() || !file.seek(0) {
            return None;
        }
        let mut header = [0; 9];
        (file.fill(&mut header) == header.len()
            && &header == HEADER
            && file.fill(pixels) == pixels.len())
        .then_some(())
    }

    pub fn open(&mut self, index: usize) -> bool {
        let ok = self.try_open(index);
        self.event(if ok { 1 } else { 2 });
        if !ok {
            self.close();
        }
        ok
    }

    pub fn event(&self, event: u32) {
        file::event(event, self.source.kind as u32);
    }

    fn try_open(&mut self, index: usize) -> bool {
        self.close();
        let Some(entry) = self.entries[..self.count].get(index) else {
            return false;
        };
        let name = self.name(*entry);
        let Some(path) = self.book_path(name) else {
            return false;
        };
        let key = hash(FNV_OFFSET, name.as_bytes());
        self.source.kind = Format::of(name);
        self.event(0);
        let Some(mut source) = File::open(&path, false) else {
            return false;
        };
        let Some(size) = source.size() else {
            return false;
        };
        if !source.seek(0) || size == 0 {
            return false;
        }
        let want = self.block.len().min(size as usize);
        if source.fill(&mut self.block[..want]) != want {
            return false;
        }
        let header = &self.block[..want];
        self.identity = hash(hash(key, &size.to_le_bytes()), header);
        self.bom = if header.starts_with(&[0xef, 0xbb, 0xbf]) {
            3
        } else {
            0
        };
        let mut fingerprint = self.identity;
        if self.source.kind == Format::Txt {
            // An incomplete final scalar at the sample boundary is normal.
            if header.contains(&0)
                || core::str::from_utf8(header)
                    .is_err_and(|e| e.error_len().is_some() || size as usize == header.len())
            {
                return false;
            }
            self.length = size - self.bom;
            if self.length == 0 {
                return false;
            }
        } else {
            self.bom = 0;
            if self.source.kind != Format::Fb2 {
                if size as usize > want {
                    if !source.seek(size - want as u32)
                        || source.fill(&mut self.block[..want]) != want
                    {
                        return false;
                    }
                    fingerprint = hash(fingerprint, &self.block[..want]);
                }
                self.identity = fingerprint;
            }
            fingerprint = hash(fingerprint, &file::stamp(&path).to_le_bytes());
        }
        if self.source.open(source, fingerprint, size).is_none() {
            return false;
        }
        let bits = u16::BITS - (self.source.count - 1).leading_zeros();
        self.mask = u32::MAX >> bits;
        if self.source.kind.fiction()
            && (self.source.select(&self.root, 0).is_none()
                || self
                    .index
                    .begin(&mut self.source, &mut self.block)
                    .is_none())
        {
            return false;
        }
        self.restore();
        let Some(start) = self.prepare(self.position) else {
            return false;
        };
        self.position = start;
        true
    }

    fn valid(&self, pos: u32) -> bool {
        if pos == NONE {
            return false;
        }
        if self.source.kind == Format::Txt {
            return pos < self.length;
        }
        if self.source.kind.fiction() {
            return u64::from(pos) < 2 * u64::from(self.source.estimate);
        }
        self.number(pos) < u32::from(self.source.count) && (pos & self.mask) < cache::LIMIT
    }

    fn number(&self, pos: u32) -> u32 {
        pos.checked_shr(self.mask.count_ones()).unwrap_or(0)
    }
    pub fn base(&self) -> u32 {
        u32::from(self.source.chapter) * self.mask.wrapping_add(1)
    }
    pub fn size(&self) -> u32 {
        self.base() + self.length
    }

    fn extend(&mut self, target: u32) -> Option<()> {
        if self.source.kind.fiction() {
            self.length = self
                .index
                .extend(&mut self.source, &mut self.block, target)?;
        } else if self.source.kind.chaptered() {
            self.source.ensure(target)?;
            self.length = self.source.len();
            if self.length > self.mask {
                return None;
            }
        }
        Some(())
    }

    /// Materialize just enough for one page, skipping image-only covers and
    /// empty spine entries. Never index or decode the rest of the book here.
    pub fn prepare(&mut self, pos: u32) -> Option<u32> {
        if !self.valid(pos) {
            return None;
        }
        let mut chapter = self.number(pos) as u16;
        let mut at = pos & self.mask;
        loop {
            self.source.select(&self.root, chapter)?;
            self.extend(at.saturating_add(LOOKAHEAD))?;
            if self.length > 0 {
                return (at < self.length).then_some(self.base() + at);
            }
            chapter = chapter.checked_add(1)?;
            at = 0;
        }
    }

    /// End of one chapter or start of the preceding one. A backward jump
    /// can require the tail of that one chapter, never subsequent chapters.
    pub fn adjacent(&mut self, forward: bool) -> Option<bool> {
        let old = self.source.chapter;
        let old_len = self.length;
        let mut next = old;
        while if forward {
            next + 1 < self.source.count
        } else {
            next > 0
        } {
            next = if forward { next + 1 } else { next - 1 };
            self.source.select(&self.root, next)?;
            self.extend(if forward { LOOKAHEAD } else { cache::LIMIT })?;
            if self.length > 0 {
                return Some(true);
            }
        }
        if next != old {
            self.source.select(&self.root, old)?;
            self.length = old_len;
        }
        Some(false)
    }

    pub fn following(&mut self, pos: u32) -> Option<bool> {
        let local = pos.checked_sub(self.base())?;
        self.extend(local.saturating_add(LOOKAHEAD))?;
        Some(local < self.length)
    }

    pub fn percent(&self, start: u32, next: u32) -> u8 {
        let kind = self.source.kind;
        let done = if kind.fiction() {
            self.index.done
        } else {
            self.source.done()
        };
        let scale = if done {
            self.length
        } else if kind.fiction() {
            self.index.estimate(self.source.estimate)
        } else {
            self.source.estimate / u32::from(self.source.count)
        };
        let scale = u64::from(scale.max(self.length).max(1));
        let fraction = if next >= self.size() && done {
            100
        } else {
            (u64::from(start.saturating_sub(self.base())) * 100 / scale).min(99)
        };
        ((u64::from(self.source.chapter) * 100 + fraction) / u64::from(self.source.count)) as u8
    }

    pub fn saved_position(&self) -> u32 {
        self.position
    }

    pub fn bookmark(&self) -> Option<u32> {
        self.bookmark
    }

    pub fn read(&mut self, offset: u32, out: &mut [u8]) -> usize {
        let Some(offset) = offset.checked_sub(self.base()) else {
            return 0;
        };
        if offset >= self.length || out.is_empty() {
            return 0;
        }
        let n = out.len().min((self.length - offset) as usize);
        if self.source.kind.fiction() {
            self.index
                .read(&mut self.source, &mut self.block, offset, &mut out[..n])
        } else {
            self.source
                .read(offset + self.bom, &mut out[..n])
                .unwrap_or(0)
        }
    }

    // FAT cannot atomically rename over an existing file. Keep two generations
    // and only overwrite the older slot. A torn record fails the checksum.
    fn slot(&self, generation: u32) -> Option<Path> {
        let mut path = self.root.with("/progress/")?;
        let mut digits = [0; 16];
        for (i, digit) in digits.iter_mut().enumerate() {
            *digit = b"0123456789abcdef"[(self.identity >> (60 - i * 4)) as usize & 15];
        }
        path.push(core::str::from_utf8(&digits).ok()?)?;
        path.push(if generation & 1 == 0 { ".a" } else { ".b" })?;
        Some(path)
    }

    fn restore(&mut self) {
        let mut checkpoint = [0; 16];
        for slot in 0..2 {
            let mut data = [0; 24];
            let Some(mut file) = self.slot(slot).and_then(|p| File::open(&p, false)) else {
                continue;
            };
            if file.fill(&mut data) != data.len()
                || &data[..4] != b"FIP1"
                || data[16..] != hash(self.identity, &data[..16]).to_le_bytes()
            {
                continue;
            }
            let generation = word(&data[4..]);
            let position = word(&data[8..]);
            let bookmark = word(&data[12..]);
            if generation & 1 != slot
                || generation <= self.generation
                || !self.valid(position)
                || (bookmark != NONE && !self.valid(bookmark))
            {
                continue;
            }
            self.generation = generation;
            self.position = position;
            self.bookmark = (bookmark != NONE).then_some(bookmark);
            if self.source.kind.fiction() {
                let seed = hash(self.source.key, &data);
                if file.fill(&mut checkpoint) != checkpoint.len()
                    || checkpoint[8..] != hash(seed, &checkpoint[..8]).to_le_bytes()
                {
                    checkpoint.fill(0);
                }
            }
        }
        if self.source.kind.fiction() {
            self.index
                .resume(self.position, self.source.estimate, &checkpoint);
        }
    }

    pub fn save(&mut self, position: u32, bookmark: Option<u32>) -> bool {
        if !self.source.active()
            || !self.valid(position)
            || bookmark.is_some_and(|b| !self.valid(b))
        {
            return false;
        }
        if position == self.position && bookmark == self.bookmark {
            return true;
        }
        let Some(generation) = self.generation.checked_add(1) else {
            return false;
        };
        let Some(file) = self
            .slot(generation)
            .and_then(|path| File::open(&path, true))
        else {
            return false;
        };
        // The original 24-byte record stays independently readable. A torn
        // FB2 checkpoint costs a fresh search but cannot discard progress.
        let mut data = [0; 40];
        data[..4].copy_from_slice(b"FIP1");
        data[4..8].copy_from_slice(&generation.to_le_bytes());
        data[8..12].copy_from_slice(&position.to_le_bytes());
        data[12..16].copy_from_slice(&bookmark.unwrap_or(NONE).to_le_bytes());
        let checksum = hash(self.identity, &data[..16]);
        data[16..24].copy_from_slice(&checksum.to_le_bytes());
        let len = if self.source.kind.fiction() {
            self.index.checkpoint(position, &mut data[24..32]);
            let signature = hash(self.source.key, &data[..32]);
            data[32..].copy_from_slice(&signature.to_le_bytes());
            40
        } else {
            24
        };
        if !file.store(&data[..len]) {
            return false;
        }
        self.generation = generation;
        self.position = position;
        self.bookmark = bookmark;
        true
    }

    pub fn read_settings(&self, out: &mut [u8]) -> usize {
        if !self.ready {
            return 0;
        }
        self.root
            .with("/settings.bin")
            .and_then(|p| File::open(&p, false))
            .map_or(0, |mut file| file.fill(out))
    }

    pub fn save_settings(&self, bytes: &[u8]) -> bool {
        self.ready
            && self
                .root
                .with("/settings.bin")
                .and_then(|p| File::open(&p, true))
                .is_some_and(|file| file.store(bytes))
    }
    // The built-in X4 campaign owns two fixed records, separate from book
    // progress, imported modules and FolioInk's .saves directory.
    fn game_record(&self) -> (u32, [u8; 48]) {
        let mut latest = (0, [0; 48]);
        for (slot, name) in GAME_SLOTS.iter().enumerate() {
            let Some(mut file) = self.root.with(name).and_then(|p| File::open(&p, false)) else {
                continue;
            };
            let mut raw = [0; 64];
            if file.size() != Some(64)
                || !file.seek(0)
                || file.fill(&mut raw) != 64
                || &raw[..4] != b"X4G1"
                || raw[56..] != hash(FNV_OFFSET, &raw[..56]).to_le_bytes()
            {
                continue;
            }
            let generation = word(&raw[4..]);
            if generation > latest.0 && generation as usize & 1 == slot {
                latest.0 = generation;
                latest.1.copy_from_slice(&raw[8..56]);
            }
        }
        latest
    }

    pub(crate) fn load_game(&self) -> Option<[u8; 48]> {
        if !self.ready {
            return None;
        }
        let (generation, state) = self.game_record();
        (generation != 0).then_some(state)
    }

    pub(crate) fn save_game(&self, state: &[u8; 48]) -> bool {
        if !self.ready {
            return false;
        }
        let (old, current) = self.game_record();
        if old != 0 && &current == state {
            return true;
        }
        let Some(generation) = old.checked_add(1) else {
            return false;
        };
        let mut raw = [0; 64];
        raw[..4].copy_from_slice(b"X4G1");
        raw[4..8].copy_from_slice(&generation.to_le_bytes());
        raw[8..56].copy_from_slice(state);
        let checksum = hash(FNV_OFFSET, &raw[..56]);
        raw[56..].copy_from_slice(&checksum.to_le_bytes());
        self.root
            .with(GAME_SLOTS[generation as usize & 1])
            .and_then(|p| File::open(&p, true))
            .is_some_and(|file| file.store(&raw))
    }
}

const GAME_SLOTS: [&str; 2] = ["/progress/x4-viy-1.a", "/progress/x4-viy-1.b"];

fn word(data: &[u8]) -> u32 {
    u32::from_le_bytes([data[0], data[1], data[2], data[3]])
}

fn basename(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn stem(name: &str) -> &str {
    if extension(name, ".fb2.zip") {
        &name[..name.len() - 8]
    } else {
        name.rsplit_once('.').map_or(name, |v| v.0)
    }
}

fn extension(name: &str, suffix: &str) -> bool {
    name.as_bytes()
        .get(name.len().saturating_sub(suffix.len())..)
        .is_some_and(|s| s.eq_ignore_ascii_case(suffix.as_bytes()))
}

// Non-cryptographic file fingerprint and torn-write detector.
pub(super) fn hash(start: u64, data: &[u8]) -> u64 {
    data.iter()
        .fold(start, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

#[cfg(all(test, not(target_os = "none")))]
mod tests;

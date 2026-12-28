//! A fixed-size shelf for the original X4. All paths are inside the card's
//! folioink/ directory. Text offsets count bytes of the displayed UTF-8 stream.
//! The UI owns page breaks and may re-read any range, including a partial rune.
//!
//! Put UTF-8 TXT or unpacked UTF-8 FB2 files directly inside /folioink/books/.
//! A shelf holds up to 64 entries and 6144 UTF-8 filename bytes in total.
//! Paths including /sdcard/ must be shorter than 256 bytes. Each book must
//! be smaller than 2 GiB. The first FB2 body is indexed at every open,
//! using a fixed 1 KiB of seek points. Images, extra bodies, DTDs and CDATA
//! are outside this subset. No write access is needed to read an existing shelf.
//! Progress and one bookmark per book use alternating /folioink/progress/
//! records. Reader preferences are stored separately in /folioink/settings.bin.
mod fb2;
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

    #[cfg(not(target_os = "none"))]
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
    ready: bool,
    names: [u8; NAME_POOL],
    entries: [Entry; MAX_FILES],
    count: usize,
    used: usize,
    source: Option<File>,
    identity: u64,
    position: u32,
    bookmark: Option<u32>,
    generation: u32,
    length: u32,
    bom: u32,
    fiction: bool,
    index: fb2::Index,
    block: [u8; 1024],
}

impl Books {
    pub const fn new() -> Self {
        Self {
            root: Path::root(),
            ready: false,
            names: [0; NAME_POOL],
            entries: [Entry { start: 0, len: 0 }; MAX_FILES],
            count: 0,
            used: 0,
            source: None,
            identity: 0,
            position: 0,
            bookmark: None,
            generation: 0,
            length: 0,
            bom: 0,
            fiction: false,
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
    }

    fn clear(&mut self) {
        self.close();
        self.ready = false;
        self.used = 0;
        self.count = 0;
    }

    /// Release the VFS descriptor before unmounting the card or sleeping.
    /// Each successful progress write is already synced and closed.
    pub fn close(&mut self) {
        self.source = None;
        self.length = 0;
        self.position = 0;
        self.bookmark = None;
        self.generation = 0;
    }

    /// Creates just our own layout on first use. A read-only shelf is valid.
    pub fn scan(&mut self) -> bool {
        self.clear();
        if self.root.len == 0 {
            return false;
        }
        let Some(books) = self.root.with("/books") else {
            return false;
        };
        file::ensure_dir(&self.root);
        file::ensure_dir(&books);
        if let Some(progress) = self.root.with("/progress") {
            file::ensure_dir(&progress);
        }
        self.ready = file::visit(&books, |name| {
            if name.len() <= 4
                || name.starts_with('.')
                || name.contains(['/', '\\'])
                || name.chars().any(char::is_control)
                || books.len + 1 + name.len() >= 256
                || self.used + name.len() > NAME_POOL
                || !(extension(name, ".txt") || extension(name, ".fb2"))
            {
                return true;
            }
            let at = self.entries[..self.count].partition_point(|entry| self.name(*entry) < name);
            self.entries.copy_within(at..self.count, at + 1);
            self.entries[at] = Entry {
                start: self.used as u16,
                len: name.len() as u8,
            };
            self.names[self.used..self.used + name.len()].copy_from_slice(name.as_bytes());
            self.used += name.len();
            self.count += 1;
            self.count < MAX_FILES
        });
        if !self.ready {
            self.count = 0;
        }
        self.ready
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
        let name = self.name(*entry);
        &name[..name.len() - 4]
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
        match self.entries[..self.count].get(index) {
            Some(entry) if extension(self.name(*entry), ".fb2") => "FB2",
            Some(_) => "TXT",
            None => "",
        }
    }

    /// Optional fixed-size PBM sidecar. Reject comments, dynamic dimensions,
    /// trailing bytes and short reads. No allocation and no FB2 image decoding.
    pub fn cover(&self, index: usize, pixels: &mut [u8; 768]) -> Option<()> {
        const HEADER: &[u8; 9] = b"P4\n64 96\n";
        if index >= self.count {
            return None;
        }
        let mut path = self.root.with("/books/")?;
        path.push(self.title(index))?;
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
        self.close();
        let Some(entry) = self.entries[..self.count].get(index) else {
            return false;
        };
        let name = self.name(*entry);
        let Some(mut path) = self.root.with("/books/") else {
            return false;
        };
        if path.push(name).is_none() {
            return false;
        }
        let key = hash(FNV_OFFSET, name.as_bytes());
        self.fiction = extension(name, ".fb2");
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
        if self.fiction {
            let Some(n) = self.index.build(&mut source, &mut self.block) else {
                return false;
            };
            self.length = n;
        } else {
            // An incomplete final scalar at the sample boundary is normal.
            if header.contains(&0)
                || core::str::from_utf8(header)
                    .is_err_and(|e| e.error_len().is_some() || size as usize == header.len())
            {
                return false;
            }
            self.length = size - self.bom;
        }
        if self.length == 0 {
            return false;
        }
        self.source = Some(source);
        self.restore();
        true
    }

    pub fn size(&self) -> u32 {
        self.length
    }

    pub fn saved_position(&self) -> u32 {
        self.position
    }

    pub fn bookmark(&self) -> Option<u32> {
        self.bookmark
    }

    pub fn read(&mut self, offset: u32, out: &mut [u8]) -> usize {
        let Some(source) = self.source.as_mut() else {
            return 0;
        };
        if offset >= self.length || out.is_empty() {
            return 0;
        }
        let n = out.len().min((self.length - offset) as usize);
        if self.fiction {
            self.index
                .read(source, &mut self.block, offset, &mut out[..n])
        } else if source.seek(offset + self.bom) {
            source.fill(&mut out[..n])
        } else {
            0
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
                || position >= self.length
                || (bookmark != NONE && bookmark >= self.length)
            {
                continue;
            }
            self.generation = generation;
            self.position = position;
            self.bookmark = (bookmark != NONE).then_some(bookmark);
        }
    }

    pub fn save(&mut self, position: u32, bookmark: Option<u32>) -> bool {
        if self.source.is_none()
            || position >= self.length
            || bookmark.is_some_and(|b| b >= self.length)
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
        let mut data = [0; 24];
        data[..4].copy_from_slice(b"FIP1");
        data[4..8].copy_from_slice(&generation.to_le_bytes());
        data[8..12].copy_from_slice(&position.to_le_bytes());
        data[12..16].copy_from_slice(&bookmark.unwrap_or(NONE).to_le_bytes());
        let checksum = hash(self.identity, &data[..16]);
        data[16..].copy_from_slice(&checksum.to_le_bytes());
        if !file.store(&data) {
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

fn extension(name: &str, suffix: &str) -> bool {
    name.as_bytes()
        .get(name.len().saturating_sub(4)..)
        .is_some_and(|s| s.eq_ignore_ascii_case(suffix.as_bytes()))
}

// Non-cryptographic file fingerprint and torn-write detector.
pub(super) fn hash(start: u64, data: &[u8]) -> u64 {
    data.iter()
        .fold(start, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

#[cfg(all(test, not(target_os = "none")))]
mod tests;

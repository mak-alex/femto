//! Incremental, card-local cache. A chapter file stores checksummed binary
//! records, never archive paths. Only a fully written prefix has a valid
//! header. All records are disposable; the original file stays read-only.
use super::{File, Path, archive::crc32, file, word};

const HEADER: u32 = 32;
const BLOCK: u32 = 8192;
pub(super) const LIMIT: u32 = 32 * 1024 * 1024;

pub(super) struct Cache {
    key: u64,
    file: File,
    pub len: u32,
    pub done: bool,
    pub crc: u32,
    partial: u32,
    checked: [Option<u32>; 2],
    path: Path,
}

fn address(offset: u32) -> u32 {
    HEADER + offset + offset / BLOCK * 4
}

impl Cache {
    pub fn open(root: &Path, key: u64) -> Option<Self> {
        let mut path = root.with("/.x4-cache")?;
        file::ensure_dir(&path);
        let mut name = *b"/0000000000000000.blk";
        for (i, c) in name[1..17].iter_mut().enumerate() {
            *c = b"0123456789abcdef"[((key >> (60 - 4 * i)) & 15) as usize];
        }
        path.push(core::str::from_utf8(&name).ok()?)?;
        let file = File::cache(&path, false)?;
        let mut cache = Self {
            key,
            file,
            len: 0,
            done: false,
            crc: 0,
            partial: 0,
            checked: [None; 2],
            path,
        };
        let size = cache.file.size()?;
        if size != 0 && !cache.restore(size) {
            drop(cache.file);
            cache.file = File::cache(&cache.path, true)?;
        }
        Some(cache)
    }

    fn restore(&mut self, size: u32) -> bool {
        let mut h = [0; HEADER as usize];
        if !self.file.seek(0)
            || self.file.fill(&mut h) != h.len()
            || &h[..4] != b"X4C1"
            || h[4..12] != self.key.to_le_bytes()
            || word(&h[28..]) != crc32(0, &h[..28])
        {
            return false;
        }
        let len = word(&h[12..]);
        if len > LIMIT || address(len) != size || h[24] > 1 {
            return false;
        }
        self.len = len;
        self.crc = word(&h[16..]);
        self.partial = word(&h[20..]);
        self.done = h[24] == 1;
        true
    }

    pub fn reset(mut self) -> Option<Self> {
        drop(self.file);
        self.file = File::cache(&self.path, true)?;
        self.clear()?;
        Some(self)
    }

    fn clear(&mut self) -> Option<()> {
        // Invalidate the old header before writing over the payload. No
        // second open for writing, including on FAT volumes with file locks.
        if !self.file.seek(0) || !self.file.write_all(&[0; HEADER as usize]) {
            return None;
        }
        self.len = 0;
        self.done = false;
        self.crc = 0;
        self.partial = 0;
        self.checked = [None; 2];
        Some(())
    }

    pub fn begin(&mut self) -> Option<()> {
        if self.len == 0 {
            self.clear()?;
        }
        self.file.seek(address(self.len)).then_some(())
    }

    pub fn push(&mut self, mut bytes: &[u8]) -> Option<()> {
        if bytes.len() > (LIMIT - self.len) as usize {
            return None;
        }
        while !bytes.is_empty() {
            let n = bytes.len().min((BLOCK - self.len % BLOCK) as usize);
            let (part, rest) = bytes.split_at(n);
            self.file.write_all(part).then_some(())?;
            self.crc = crc32(self.crc, part);
            self.partial = crc32(self.partial, part);
            self.len += n as u32;
            if self.len.is_multiple_of(BLOCK) {
                self.file
                    .write_all(&self.partial.to_le_bytes())
                    .then_some(())?;
                self.partial = 0;
            }
            bytes = rest;
        }
        Some(())
    }

    pub fn commit(&mut self) -> Option<()> {
        let mut h = [0; HEADER as usize];
        h[..4].copy_from_slice(b"X4C1");
        h[4..12].copy_from_slice(&self.key.to_le_bytes());
        h[12..16].copy_from_slice(&self.len.to_le_bytes());
        h[16..20].copy_from_slice(&self.crc.to_le_bytes());
        h[20..24].copy_from_slice(&self.partial.to_le_bytes());
        h[24] = self.done as u8;
        let checksum = crc32(0, &h[..28]);
        h[28..].copy_from_slice(&checksum.to_le_bytes());
        self.checked = [None; 2];
        (self.file.seek(0) && self.file.write_all(&h) && self.file.sync()).then_some(())
    }

    fn check(&mut self, index: u32) -> Option<()> {
        let slot = index as usize % 2;
        if self.checked[slot] == Some(index) {
            return Some(());
        }
        let at = index * BLOCK;
        self.file.seek(address(at)).then_some(())?;
        let mut left = BLOCK.min(self.len.checked_sub(at)?);
        let mut crc = 0;
        let mut buf = [0; 1024];
        while left != 0 {
            let n = buf.len().min(left as usize);
            (self.file.fill(&mut buf[..n]) == n).then_some(())?;
            crc = crc32(crc, &buf[..n]);
            left -= n as u32;
        }
        let expected = if self.len - at >= BLOCK {
            let mut b = [0; 4];
            (self.file.fill(&mut b) == 4).then_some(())?;
            word(&b)
        } else {
            self.partial
        };
        if crc != expected {
            return None;
        }
        self.checked[slot] = Some(index);
        Some(())
    }

    pub fn read(&mut self, mut at: u32, mut out: &mut [u8]) -> Option<usize> {
        let mut total = 0;
        while at < self.len && !out.is_empty() {
            self.check(at / BLOCK)?;
            let n = out
                .len()
                .min((BLOCK - at % BLOCK).min(self.len - at) as usize);
            (self.file.seek(address(at)) && self.file.fill(&mut out[..n]) == n).then_some(())?;
            at += n as u32;
            out = &mut out[n..];
            total += n;
        }
        Some(total)
    }
}

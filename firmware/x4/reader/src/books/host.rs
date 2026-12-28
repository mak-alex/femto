//! Host-only shelf for UI tests and previews.
use super::{Path, Stats};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

pub fn report(_: &Stats) {}
pub fn event(_: u32, _: u32) {}
pub fn stamp(path: &Path) -> u64 {
    fs::metadata(path.as_str())
        .and_then(|s| s.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as u64)
}
pub fn pause() {}

// FAT has no symlinks. Keep the host fixture inside its test card as well.
fn allowed(path: &Path) -> bool {
    !std::path::Path::new(path.as_str())
        .ancestors()
        .any(|p| p.is_symlink())
}

pub fn ensure_dir(path: &Path) {
    if allowed(path) {
        let _ = fs::create_dir(path.as_str());
    }
}

pub fn visit(path: &Path, mut accept: impl FnMut(&str, bool) -> bool) -> bool {
    if !allowed(path) {
        return false;
    }
    let Ok(dir) = fs::read_dir(path.as_str()) else {
        return false;
    };
    for entry in dir {
        let Ok(entry) = entry else { return false };
        let name = entry.file_name();
        let (text, folder) = match entry.file_type() {
            Ok(kind) if kind.is_dir() || kind.is_file() => {
                (name.to_str().unwrap_or(""), kind.is_dir())
            }
            _ => (".", false),
        };
        if !accept(text, folder) {
            break;
        }
    }
    true
}

pub struct File(fs::File);
impl File {
    pub fn open(path: &Path, create: bool) -> Option<Self> {
        if !allowed(path) {
            return None;
        }
        let path = std::path::Path::new(path.as_str());
        OpenOptions::new()
            .read(!create)
            .write(create)
            .truncate(create)
            .create(create)
            .open(path)
            .ok()
            .map(Self)
    }
    pub fn cache(path: &Path, reset: bool) -> Option<Self> {
        if !allowed(path) {
            return None;
        }
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(reset)
            .open(path.as_str())
            .ok()
            .map(Self)
    }
    pub fn sync(&mut self) -> bool {
        self.0.sync_data().is_ok()
    }
    pub fn write_all(&mut self, bytes: &[u8]) -> bool {
        self.0.write_all(bytes).is_ok()
    }
    pub fn size(&mut self) -> Option<u32> {
        u32::try_from(self.0.metadata().ok()?.len())
            .ok()
            .filter(|n| *n <= i32::MAX as u32)
    }
    pub fn seek(&mut self, offset: u32) -> bool {
        self.0.seek(SeekFrom::Start(offset.into())).is_ok()
    }
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        self.0.read(out).unwrap_or(0)
    }
    pub fn store(mut self, bytes: &[u8]) -> bool {
        self.0
            .write_all(bytes)
            .and_then(|_| self.0.sync_all())
            .is_ok()
    }
}

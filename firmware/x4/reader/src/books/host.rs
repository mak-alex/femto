//! Host-only shelf for UI tests and previews.
use super::Path;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

pub fn ensure_dir(path: &Path) {
    let _ = fs::create_dir(path.as_str());
}

pub fn visit(path: &Path, mut accept: impl FnMut(&str) -> bool) -> bool {
    let Ok(dir) = fs::read_dir(path.as_str()) else {
        return false;
    };
    for entry in dir {
        let Ok(entry) = entry else { return false };
        if entry.file_type().is_ok_and(|kind| kind.is_file())
            && let Some(name) = entry.file_name().to_str()
            && !accept(name)
        {
            break;
        }
    }
    true
}

pub struct File(fs::File);
impl File {
    pub fn open(path: &Path, create: bool) -> Option<Self> {
        let path = std::path::Path::new(path.as_str());
        if path.is_symlink() || path.parent()?.is_symlink() {
            return None;
        }
        OpenOptions::new()
            .read(!create)
            .write(create)
            .truncate(create)
            .create(create)
            .open(path)
            .ok()
            .map(Self)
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

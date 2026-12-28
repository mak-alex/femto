//! ESP-IDF VFS adapter. Also exercised on Linux by test-c-abi.
use super::{Path, Stats};
use core::ffi::{c_char, c_int, c_void};

// Let ESP-IDF own DIR, dirent, off_t and platform-specific open flags.
unsafe extern "C" {
    fn folioink_books_open_dir(path: *const c_char) -> *mut c_void;
    fn folioink_books_next(
        dir: *mut c_void,
        dest: *mut c_char,
        size: usize,
        folder: *mut bool,
    ) -> c_int;
    fn folioink_books_event(event: u32, kind: u32);
    fn folioink_books_stamp(path: *const c_char) -> u64;
    fn folioink_books_cache(path: *const c_char, reset: bool) -> c_int;
    fn folioink_books_report(counts: *const Stats);
    fn folioink_books_close_dir(dir: *mut c_void);
    fn folioink_books_open(path: *const c_char, create: bool) -> c_int;
    fn folioink_books_seek(fd: c_int, offset: c_int, end: bool) -> c_int;
    fn folioink_books_mkdir(path: *const c_char);
    fn read(fd: c_int, data: *mut c_void, size: usize) -> isize;
    fn write(fd: c_int, data: *const c_void, size: usize) -> isize;
    fn fsync(fd: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn vTaskDelay(ticks: u32);
}

pub fn ensure_dir(path: &Path) {
    // Existing and read-only libraries are both usable. Opening the
    // directory below is the authority on whether we can actually browse.
    unsafe { folioink_books_mkdir(path.c_str()) };
}

pub fn report(counts: &Stats) {
    unsafe { folioink_books_report(counts) };
}

pub fn event(event: u32, kind: u32) {
    unsafe { folioink_books_event(event, kind) }
}
pub fn stamp(path: &Path) -> u64 {
    unsafe { folioink_books_stamp(path.c_str()) }
}
pub fn pause() {
    unsafe { vTaskDelay(1) };
}

pub fn visit(path: &Path, mut accept: impl FnMut(&str, bool) -> bool) -> bool {
    let dir = unsafe { folioink_books_open_dir(path.c_str()) };
    if dir.is_null() {
        return false;
    }
    let mut name = [0u8; 256];
    let ok = loop {
        let mut folder = false;
        let n =
            unsafe { folioink_books_next(dir, name.as_mut_ptr().cast(), name.len(), &mut folder) };
        if n == 0 || n == -1 {
            break n == 0;
        }
        // Every entry consumes scan budget, even a special file or a name
        // too large for our path buffer. Empty names cannot come from FAT.
        let value = if n == -2 {
            "."
        } else {
            name.get(..n as usize)
                .and_then(|bytes| core::str::from_utf8(bytes).ok())
                .unwrap_or("")
        };
        if !accept(value, folder) {
            break true;
        }
    };
    unsafe { folioink_books_close_dir(dir) };
    ok
}

pub struct File {
    fd: c_int,
    bytes_since_yield: usize,
}
impl File {
    pub fn open(path: &Path, create: bool) -> Option<Self> {
        let fd = unsafe { folioink_books_open(path.c_str(), create) };
        if fd < 0 {
            None
        } else {
            Some(Self {
                fd,
                bytes_since_yield: 0,
            })
        }
    }

    pub fn cache(path: &Path, reset: bool) -> Option<Self> {
        let fd = unsafe { folioink_books_cache(path.c_str(), reset) };
        (fd >= 0).then_some(Self {
            fd,
            bytes_since_yield: 0,
        })
    }
    pub fn sync(&mut self) -> bool {
        unsafe { fsync(self.fd) == 0 }
    }
    pub fn size(&mut self) -> Option<u32> {
        let n = unsafe { folioink_books_seek(self.fd, 0, true) };
        u32::try_from(n).ok()
    }

    pub fn seek(&mut self, offset: u32) -> bool {
        offset <= i32::MAX as u32
            && unsafe { folioink_books_seek(self.fd, offset as i32, false) } == offset as i32
    }

    pub fn read(&mut self, out: &mut [u8]) -> usize {
        // On the single-core C3 let the watchdog's idle task run while
        // indexing a long FictionBook even if the card never blocks.
        if self.bytes_since_yield >= 64 * 1024 {
            unsafe { vTaskDelay(1) };
            self.bytes_since_yield = 0;
        }
        let n = unsafe { read(self.fd, out.as_mut_ptr().cast(), out.len()) }.max(0) as usize;
        self.bytes_since_yield += n;
        n
    }

    pub fn write_all(&mut self, mut bytes: &[u8]) -> bool {
        while !bytes.is_empty() {
            let n = unsafe { write(self.fd, bytes.as_ptr().cast(), bytes.len()) };
            if n <= 0 {
                return false;
            }
            bytes = &bytes[n as usize..];
        }
        true
    }
    pub fn store(mut self, bytes: &[u8]) -> bool {
        if !self.write_all(bytes) {
            return false;
        }
        let fd = core::mem::replace(&mut self.fd, -1);
        let synced = unsafe { fsync(fd) } == 0;
        (unsafe { close(fd) == 0 }) && synced
    }
}
impl Drop for File {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe { close(self.fd) };
        }
    }
}

impl Path {
    fn c_str(&self) -> *const core::ffi::c_char {
        self.bytes.as_ptr().cast()
    }
}

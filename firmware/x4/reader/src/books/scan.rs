//! Bounded, breadth-first traversal. A single directory handle is live at
//! any time, including when the library has more than 64 books.
use super::{Books, Entry, MAX_FILES, NAME_POOL, basename, extension, file};

const MAX_DEPTH: usize = 8;
const SCAN_LIMIT: usize = 4096;
const QUEUE_BYTES: usize = 4096;

// Mirrors scan_stats_t in main/books.c. Count extensions even after the shelf
// fills, so an unsupported card and a genuinely empty one are distinguishable.
#[repr(C)]
pub(super) struct Stats {
    txt: u32,
    fb2: u32,
    epub: u32,
    opub: u32,
    pub(super) fb2zip: u32,
    pub(super) zip: u32,
    pub(super) xtc: u32,
    other: u32,
    hidden: u32,
    pub(super) cut: u32,
    listed: u32,
}

impl Stats {
    pub(super) const fn new() -> Self {
        Self {
            txt: 0,
            fb2: 0,
            epub: 0,
            opub: 0,
            listed: 0,
            fb2zip: 0,
            zip: 0,
            xtc: 0,
            other: 0,
            hidden: 0,
            cut: 0,
        }
    }

    fn book(&mut self, name: &str) -> bool {
        if extension(name, ".txt") {
            self.txt += 1;
        } else if extension(name, ".fb2") {
            self.fb2 += 1;
        } else if extension(name, ".opub") {
            self.opub += 1;
        } else if extension(name, ".epub") {
            self.epub += 1;
        } else if extension(name, ".fb2.zip") || extension(name, ".fbz") {
            self.fb2zip += 1;
        } else if extension(name, ".zip") {
            self.zip += 1;
        } else {
            if [".xtc", ".xtch", ".xth"]
                .iter()
                .any(|ext| extension(name, ext))
            {
                self.xtc += 1;
            } else {
                self.other += 1;
            }
            return false;
        }
        true
    }
}

fn hidden(name: &str) -> bool {
    name.starts_with('.')
        || name.contains(['/', '\\', ':'])
        || name.chars().any(char::is_control)
        || [
            "System Volume Information",
            "$RECYCLE.BIN",
            "RECYCLER",
            "RECYCLED",
            "LOST.DIR",
            "__MACOSX",
        ]
        .iter()
        .any(|item| name.eq_ignore_ascii_case(item))
}

// A NUL-terminated queue of card-relative directories. Compact only when
// new entries need the space already consumed. No recursion or heap growth.
struct Pending {
    bytes: [u8; QUEUE_BYTES],
    head: usize,
    tail: usize,
}

impl Pending {
    fn push(&mut self, path: &str) -> bool {
        let n = path.len() + 1;
        if self.tail + n > self.bytes.len() && self.head > 0 {
            self.bytes.copy_within(self.head..self.tail, 0);
            self.tail -= self.head;
            self.head = 0;
        }
        if self.tail + n > self.bytes.len() {
            return false;
        }
        self.bytes[self.tail..self.tail + path.len()].copy_from_slice(path.as_bytes());
        self.tail += n;
        self.bytes[self.tail - 1] = 0;
        true
    }

    fn pop(&mut self) -> Option<&str> {
        let range = &self.bytes[self.head..self.tail];
        let n = range.iter().position(|&b| b == 0)?;
        self.head += n + 1;
        core::str::from_utf8(&range[..n]).ok()
    }
}

impl Books {
    pub fn scan(&mut self) -> bool {
        self.clear();
        if self.mount_len == 0 || self.root.len == 0 {
            return false;
        }
        file::ensure_dir(&self.root);
        for dir in ["/books", "/progress"] {
            if let Some(path) = self.root.with(dir) {
                file::ensure_dir(&path);
            }
        }
        // Visit the original shelf first so a large card cannot evict books
        // already imported there. An empty path represents the card root.
        let mut pending = Pending {
            bytes: [0; QUEUE_BYTES],
            head: 0,
            tail: 0,
        };
        if let Some(books) = self.root.with("/books") {
            pending.push(&books.as_str()[self.mount_len..]);
        }
        pending.push("");
        let mut visited_legacy = false;
        let mut remaining = SCAN_LIMIT;
        while let Some(next) = pending.pop() {
            let Some(dir) = self.mount().with(next) else {
                self.stats.cut += 1;
                continue;
            };
            let root = dir.len == self.mount_len;
            let rel = &dir.as_str()[self.mount_len..];
            let depth = rel.bytes().filter(|&b| b == b'/').count();
            let private = dir.as_str().eq_ignore_ascii_case(self.root.as_str());
            let legacy = dir.as_str().rsplit_once('/').is_some_and(|(parent, leaf)| {
                parent.eq_ignore_ascii_case(self.root.as_str())
                    && leaf.eq_ignore_ascii_case("books")
            });
            let ok = file::visit(&dir, |name, folder| {
                if remaining == 0 {
                    self.stats.cut += 1;
                    return false;
                }
                remaining -= 1;
                if remaining % 64 == 0 {
                    file::pause();
                }
                if name.is_empty() {
                    self.stats.cut += 1;
                    return true;
                }
                if hidden(name)
                    || (private
                        && (name.eq_ignore_ascii_case("progress")
                            || name.eq_ignore_ascii_case("settings.bin")))
                {
                    self.stats.hidden += 1;
                    return true;
                }
                if folder && private && visited_legacy && name.eq_ignore_ascii_case("books") {
                    return true;
                }
                if !folder && !self.stats.book(name) {
                    return true;
                }
                let Some(path) = dir.with("/").and_then(|p| p.with(name)) else {
                    self.stats.cut += 1;
                    return true;
                };
                let relative = &path.as_str()[self.mount_len..];
                if folder {
                    if depth >= MAX_DEPTH || !pending.push(relative) {
                        self.stats.cut += 1;
                    }
                } else {
                    self.add(if legacy { name } else { relative });
                }
                true
            });
            if root {
                self.ready = ok;
                if !ok {
                    self.count = 0;
                    self.stats.cut += 1;
                    break;
                }
            } else if legacy && !visited_legacy {
                // A read-only volume need not have a /folioink/books folder.
                // If the scan budget is exhausted here, the shelf is usable.
                visited_legacy = ok;
                self.ready = ok || self.ready;
            } else if !ok {
                self.stats.cut += 1;
            }
            if remaining == 0 {
                if pending.head != pending.tail {
                    self.stats.cut += 1;
                }
                break;
            }
        }
        self.stats.listed = self.count as u32;
        file::report(&self.stats);
        self.ready
    }

    fn add(&mut self, name: &str) {
        if self.count >= MAX_FILES || self.used + name.len() > NAME_POOL {
            self.stats.cut += 1;
            return;
        }
        let key = (basename(name), name);
        let at = self.entries[..self.count].partition_point(|entry| {
            let old = self.name(*entry);
            (basename(old), old) < key
        });
        self.entries.copy_within(at..self.count, at + 1);
        self.entries[at] = Entry {
            start: self.used as u16,
            len: name.len() as u8,
        };
        self.names[self.used..self.used + name.len()].copy_from_slice(name.as_bytes());
        self.used += name.len();
        self.count += 1;
    }
}

//! Read-only discovery of supported books on a Picco SD card.
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Default, Serialize)]
pub struct Inventory {
    folders: BTreeMap<String, usize>,
    books: usize,
    opub: usize,
    samples: Vec<Sample>,
    errors: usize,
    truncated: bool,
}

#[derive(Serialize)]
struct Sample {
    path: PathBuf,
    header: &'static str,
    size_bytes: Option<u64>,
    version_bytes: Option<[u8; 4]>,
    size_matches: Option<bool>,
}

impl Sample {
    fn inspect(path: &Path, relative: &Path) -> Self {
        let mut sample = Self {
            path: relative.to_owned(),
            header: "unreadable",
            size_bytes: None,
            version_bytes: None,
            size_matches: None,
        };
        let Ok(mut file) = fs::File::open(path) else {
            return sample;
        };
        sample.size_bytes = file.metadata().ok().map(|m| m.len());
        let mut bytes = [0; 100];
        if file.read_exact(&mut bytes[..48]).is_err() {
            return sample;
        }
        if &bytes[44..48] == b"BFPE" {
            sample.header = "BFPE";
            sample.version_bytes = Some([bytes[40], bytes[41], bytes[42], bytes[43]]);
            if file.read_exact(&mut bytes[48..]).is_ok() {
                let length = u32::from_le_bytes([bytes[96], bytes[97], bytes[98], bytes[99]]);
                sample.size_matches = sample.size_bytes.map(|size| u64::from(length) == size);
            }
        } else if bytes.starts_with(b"PK\x03\x04") {
            sample.header = "ZIP";
        } else {
            sample.header = "unknown";
        }
        sample
    }
}

const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 16_384;
const MAX_DIRS: usize = 512;

#[cfg(test)]
thread_local! {
    static TEST_LIBRARY: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Only the built-in Picco library opts into external books.
pub(crate) fn mount(library: &Path) -> Option<&Path> {
    #[cfg(test)]
    if TEST_LIBRARY.with_borrow(|value| value.as_deref() == Some(library)) {
        return library.parent();
    }
    if cfg!(target_os = "espidf") && library == Path::new("/sdcard/folioink") {
        library.parent()
    } else {
        None
    }
}

fn visible(name: &str) -> bool {
    !name.starts_with('.')
        && !name.ends_with([' ', '.'])
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':'))
        && ![
            "System Volume Information",
            "$RECYCLE.BIN",
            "LOST.DIR",
            "RECYCLER",
        ]
        .iter()
        .any(|reserved| name.eq_ignore_ascii_case(reserved))
}

fn opub(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("opub"))
}

/// An untrusted cache record must obey the same scope as a discovered book.
pub(crate) fn external_book(library: &Path, path: &Path) -> bool {
    let Some(card) = mount(library) else {
        return false;
    };
    let Ok(relative) = path.strip_prefix(card) else {
        return false;
    };
    path.as_os_str().len() <= 1024
        && crate::document::is_book(path)
        && relative.components().count() <= MAX_DEPTH + 1
        && relative.iter().enumerate().all(|(depth, part)| {
            part.to_str().is_some_and(|name| {
                visible(name) && (depth != 0 || !name.eq_ignore_ascii_case("folioink"))
            })
        })
}

/// One active directory at a time. Picco shares its eight FAT handles with
/// the reader, state journal, index writer and currently opening document.
pub(super) struct Walk {
    root: PathBuf,
    pending: Vec<PathBuf>,
    current: Option<fs::ReadDir>,
    entries: usize,
    dirs: usize,
    pending_bytes: usize,
}

pub(super) enum Step {
    Skip,
    Folder(PathBuf),
    Book(fs::DirEntry),
    Limit,
    Done,
}

impl Walk {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            pending: vec![root.to_owned()],
            current: None,
            entries: 0,
            dirs: 0,
            pending_bytes: root.as_os_str().len(),
        }
    }

    pub(super) fn step(&mut self) -> std::io::Result<Step> {
        let Some(dir) = self.current.as_mut() else {
            let Some(path) = self.pending.pop() else {
                return Ok(Step::Done);
            };
            self.pending_bytes -= path.as_os_str().len();
            self.current = Some(fs::read_dir(&path)?);
            return Ok(if path.parent() == Some(self.root.as_path()) {
                Step::Folder(path)
            } else {
                Step::Skip
            });
        };
        let Some(entry) = dir.next() else {
            self.current = None;
            return Ok(Step::Skip);
        };
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Ok(Step::Limit);
        }
        let entry = entry?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return Err(std::io::Error::other("non-UTF-8 card entry"));
        };
        if !visible(name)
            || (path.parent() == Some(&self.root) && name.eq_ignore_ascii_case("folioink"))
        {
            return Ok(Step::Skip);
        }
        if path.as_os_str().len() > 1024 {
            return Ok(Step::Limit);
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            self.dirs += 1;
            self.pending_bytes += path.as_os_str().len();
            if self.dirs > MAX_DIRS
                || self.pending_bytes > 64 * 1024
                || path.components().count() > self.root.components().count() + MAX_DEPTH
            {
                return Ok(Step::Limit);
            }
            self.pending.push(path);
        } else if kind.is_file() && crate::document::is_book(&path) {
            return Ok(Step::Book(entry));
        }
        Ok(Step::Skip)
    }
}

/// On-demand USB diagnostic. Only two OPUB files are sampled, up to
/// 100 header bytes each. No file contents leave the card.
pub fn inventory(root: &Path) -> Inventory {
    let mut report = Inventory::default();
    let mut walk = Walk::new(root);
    loop {
        match walk.step() {
            Ok(Step::Done) => break,
            Ok(Step::Limit) => {
                report.truncated = true;
                break;
            }
            Ok(Step::Skip) => (),
            Err(_) => report.errors += 1,
            Ok(Step::Folder(folder)) => {
                if let Some(name) = folder.file_name().and_then(|n| n.to_str()) {
                    report.folders.insert(name.to_owned(), 0);
                }
            }
            Ok(Step::Book(entry)) => {
                let path = entry.path();
                let Ok(relative) = path.strip_prefix(root) else {
                    report.errors += 1;
                    continue;
                };
                report.books += 1;
                // Preserve the original OPUB-only directory counts and probes.
                if !opub(&path) {
                    continue;
                }
                report.opub += 1;
                if let Some(folder) = relative.iter().next().and_then(|n| n.to_str())
                    && let Some(count) = report.folders.get_mut(folder)
                {
                    *count += 1;
                }
                if report.samples.len() < 2 {
                    let sample = Sample::inspect(&path, relative);
                    if sample.header == "unreadable" {
                        report.errors += 1;
                    }
                    report.samples.push(sample);
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_books_can_be_read_and_indexed_but_not_deleted_or_modified() {
        use crate::library_cache::{Cache, FileStamp};
        use crate::state::{Library, LibraryScan};
        let card = tempfile::tempdir().unwrap();
        let root = card.path().canonicalize().unwrap();
        let data = root.join("folioink");
        let books = root.join("Сага о копье/Книги");
        fs::create_dir_all(&books).unwrap();
        fs::create_dir(&data).unwrap();
        let book = books.join("Книга.opub");
        let other = books.join("outside.txt");
        fs::write(&book, b"reader fixture").unwrap();
        fs::write(&other, b"reader fixture").unwrap();
        let local = data.join("book.txt");
        fs::write(&local, b"local").unwrap();
        assert!(Cache::open_book(&data, &book, 10).is_err());
        TEST_LIBRARY.with_borrow_mut(|value| *value = Some(data.clone()));
        let stamp = FileStamp::read(&fs::File::open(&book).unwrap());
        let meta = crate::document::Document::open(&other).unwrap().metadata;
        Cache::record_open(&data, &book, &meta, stamp, 10).unwrap();
        assert!(
            Cache::open_book(&data, &book, 10)
                .unwrap()
                .identity
                .is_some()
        );
        assert!(Cache::open_book(&data, &other, 10).is_ok());
        assert!(Cache::delete_book(&data, &other, 10).is_err());
        assert!(Cache::delete_book(&data, &book, 10).is_err());
        let mut scan = LibraryScan::refresh(&data, 10).unwrap();
        let library = (0..50).find_map(|_| scan.step().unwrap()).unwrap();
        assert_eq!(library.entries.len(), 3, "{:?}", library.errors);
        assert_eq!(scan.cache_hits(), 1);
        assert_eq!(Library::load_cached(&data, 10).unwrap().entries.len(), 3);
        assert!(library.entries.iter().any(|entry| entry.path == book));
        assert!(library.entries.iter().any(|entry| entry.path == local));
        crate::inpx::export(&data, &library).unwrap();
        let archive = fs::read(data.join("folioink.inpx")).unwrap();
        let text = String::from_utf8_lossy(&archive);
        assert!(
            text.lines().any(|line| line.contains("\x04opub\x04")
                && line.ends_with("\x04Сага о копье/Книги\x04"))
        );
        assert!(
            text.lines()
                .any(|line| line.contains("\x04txt\x04") && line.ends_with("\x04folioink\x04"))
        );
        let mut unsafe_snapshot = library.clone();
        assert_eq!(fs::read(&other).unwrap(), b"reader fixture");
        unsafe_snapshot.entries[0].path = root.join(".hidden/secret.txt");
        assert!(crate::inpx::export(&data, &unsafe_snapshot).is_err());
        assert_eq!(fs::read(data.join("folioink.inpx")).unwrap(), archive);
        assert_eq!(fs::read(&book).unwrap(), b"reader fixture");
        assert_eq!(fs::read_dir(&books).unwrap().count(), 2);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        assert!(data.join(".folioink-library-cache.json").is_file());
        TEST_LIBRARY.with_borrow_mut(|value| *value = None);
    }

    #[test]
    fn card_paths_in_cache_must_stay_in_the_scanned_tree() {
        let data = Path::new("/card/folioink");
        TEST_LIBRARY.with_borrow_mut(|value| *value = Some(data.to_owned()));
        assert!(external_book(data, Path::new("/card/a/b.OPUB")));
        for extension in ["fb2", "Fb2.zip", "fbz", "txt", "epub", "opub"] {
            assert!(external_book(
                data,
                &Path::new("/card").join(format!("book.{extension}"))
            ));
        }
        for path in [
            "/card/book.zip",
            "/card/.hidden/book.txt",
            "/card/a/../x.opub",
            "/card/.hidden/x.opub",
            "/card/a/System Volume Information/x.opub",
            "/card/a/b/c/d/e/f/g/h/i/x.opub",
            "/card/FolioInk/x.opub",
            "/card/.. /x.opub",
            "/card/a\\b.opub",
            "/card-other/x.opub",
        ] {
            assert!(!external_book(data, Path::new(path)), "{path}");
        }
        TEST_LIBRARY.with_borrow_mut(|value| *value = None);
    }

    #[test]
    fn inventory_ignores_private_files_and_never_descends_into_folioink() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        for dir in [
            "Сага/Книги",
            "empty",
            "FOLIOINK",
            "System Volume Information",
            "a/.hidden",
            "$RECYCLE.BIN",
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for f in [
            "FOLIOINK/book.opub",
            "System Volume Information/x.opub",
            "a/.hidden/x.opub",
            "$RECYCLE.BIN/x.opub",
            ".system.opub",
            "Сага/note.txt",
        ] {
            fs::write(root.join(f), b"private").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("FOLIOINK"), root.join("alias")).unwrap();
        let mut header = [0; 104];
        header[40..48].copy_from_slice(b"\0\x01\0\x03BFPE");
        header[96..100].copy_from_slice(&104u32.to_le_bytes());
        for f in ["Сага/Книги/Книга.OPUB", "a.opub", "Сага/Книги/Второй.opub"]
        {
            fs::write(root.join(f), header).unwrap();
        }
        let report = inventory(root);
        assert_eq!(report.books, 4);
        assert_eq!(report.opub, 3);
        for sample in &report.samples {
            assert_eq!(sample.size_bytes, Some(104));
            assert_eq!(sample.version_bytes, Some([0, 1, 0, 3]));
            assert_eq!(sample.size_matches, Some(true));
        }
        assert_eq!(report.folders.len(), 3);
        assert_eq!(report.folders["Сага"], 2);
        assert_eq!(report.folders["empty"], 0);
        assert_eq!(report.samples.len(), 2);
        assert!(
            report
                .samples
                .iter()
                .all(|s| s.header == "BFPE" && !s.path.is_absolute())
        );
        assert_eq!(report.errors, 0);
        assert!(!report.truncated);
        assert!(!root.join(".folioink-library-cache.json").exists());
    }

    #[test]
    fn sample_preserves_bfpe_version_and_distinguishes_truncation() {
        let card = tempfile::tempdir().unwrap();
        let path = card.path().join("sample.opub");
        let mut bytes = [0; 104];
        bytes[40..48].copy_from_slice(b"\0\x01\0\x02BFPE");
        bytes[96..100].copy_from_slice(&205u32.to_le_bytes());
        for size in [0, 47, 48, 99, 104] {
            fs::write(&path, &bytes[..size]).unwrap();
            let report = inventory(card.path());
            let sample = &report.samples[0];
            assert_eq!(sample.size_bytes, Some(size as u64));
            assert_eq!(sample.version_bytes, (size >= 48).then_some([0, 1, 0, 2]));
            assert_eq!(sample.size_matches, (size >= 100).then_some(false));
            assert_eq!(report.errors, usize::from(size < 48));
        }
    }

    #[test]
    fn inventory_reports_depth_and_io_limits() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let deep = root.join("a/b/c/d/e/f/g/h/i");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("x.opub"), b"private").unwrap();
        let report = inventory(root);
        assert!(report.truncated);
        assert_eq!(report.opub, 0);
        assert_eq!(inventory(&root.join("missing")).errors, 1);
    }
}

//! Bounded staging and validation before platform-specific no-replacement publication.
use crate::{
    Error, Result,
    document::{Document, Metadata},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
static NEXT: AtomicU32 = AtomicU32::new(0);
struct Temporary {
    path: PathBuf,
    file: Option<File>,
}
impl Drop for Temporary {
    fn drop(&mut self) {
        self.file.take();
        let _ = fs::remove_file(&self.path);
    }
}
pub struct Staged {
    temporary: Temporary,
    bytes: u64,
}
pub struct Ready {
    temporary: Temporary,
    destination: PathBuf,
    pub metadata: Metadata,
    pub bytes: u64,
}
/// Check an unpublished transfer with the same decoders used for reading.
/// The extension is a local choice, never a filename supplied by a server.
pub fn validate_file(
    mut file: File,
    extension: &str,
    mut check: impl FnMut() -> io::Result<()>,
) -> Result<Metadata> {
    if !matches!(extension, "epub" | "fb2" | "fb2.zip" | "txt") {
        return Err(Error::Document("unsupported download format".into()));
    }
    if extension == "txt" {
        // The normal plain-text reader accepts legacy single-byte encodings.
        // Reject binary data or HTML error pages served as text/plain first.
        let mut prefix = [0; 1024];
        let len = file.metadata()?.len().min(prefix.len() as u64) as usize;
        file.read_exact(&mut prefix[..len])?;
        let prefix = &prefix[..len];
        let utf16 = prefix.starts_with(&[0xff, 0xfe]) || prefix.starts_with(&[0xfe, 0xff]);
        let head = String::from_utf8_lossy(prefix.strip_prefix(b"\xef\xbb\xbf").unwrap_or(prefix))
            .trim_start()
            .to_ascii_lowercase();
        if len == 0
            || !utf16
                && (prefix.contains(&0)
                    || head.starts_with("<html")
                    || head.starts_with("<!doctype html")
                    || head.starts_with("pk\x03\x04"))
        {
            return Err(Error::Document("invalid TXT download".into()));
        }
    }
    // from_file rewinds and hashes this exact descriptor. The logical path
    // simply selects the parser while the temporary file retains .part.
    let logical = PathBuf::from(format!("book.{extension}"));
    let mut document = Document::from_file(&logical, file, &mut check)?;
    check()?;
    document.chapter(0)?;
    Ok(document.metadata.clone())
}

impl Staged {
    pub fn new(directory: &Path) -> Result<Self> {
        for _ in 0..1024 {
            let id = loop {
                let old = NEXT.load(Ordering::Relaxed);
                let next = old
                    .checked_add(1)
                    .ok_or(Error::Limit("download staging IDs"))?;
                if NEXT
                    .compare_exchange_weak(old, next, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
                {
                    break old;
                }
            };
            let path = directory.join(format!(".folioink-download-{id:08x}.part"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return Ok(Self {
                        temporary: Temporary {
                            path,
                            file: Some(file),
                        },
                        bytes: 0,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(Error::Limit("download staging collisions"))
    }
    pub fn validate(self) -> Result<Ready> {
        self.validate_as("epub", || Ok(()))
    }
    pub fn validate_as(
        mut self,
        extension: &str,
        check: impl FnMut() -> io::Result<()>,
    ) -> Result<Ready> {
        let mut file = self.temporary.file.take().expect("staging file owned");
        file.flush()?;
        file.sync_all()?;
        drop(file);
        let mut file = File::open(&self.temporary.path)?;
        // Some Atom feeds label /fb2 as FictionBook XML yet deliver a ZIP.
        // The signature chooses which validator to run, never whether to run it.
        let extension = if matches!(extension, "fb2" | "fb2.zip") {
            let mut signature = [0; 4];
            file.read_exact(&mut signature)?;
            if signature == *b"PK\x03\x04" {
                "fb2.zip"
            } else {
                "fb2"
            }
        } else {
            extension
        };
        let metadata = validate_file(file, extension, check)?;
        if metadata.id.len() != 64 || !metadata.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Document("invalid book content hash".into()));
        }
        let destination = self
            .temporary
            .path
            .parent()
            .expect("staging parent")
            .join(format!("book-{}.{extension}", metadata.id));
        Ok(Ready {
            temporary: self.temporary,
            destination,
            metadata,
            bytes: self.bytes,
        })
    }
}
impl Write for Staged {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > MAX_BYTES - self.bytes {
            return Err(io::Error::other("download size limit"));
        }
        let count = self
            .temporary
            .file
            .as_mut()
            .expect("staging file owned")
            .write(bytes)?;
        self.bytes += count as u64;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.temporary
            .file
            .as_mut()
            .expect("staging file owned")
            .flush()
    }
}
impl Ready {
    /// The callback must publish atomically without replacing an existing path.
    /// All validation handles are closed; the caller must keep storage mounted.
    pub fn publish(self, publish: impl FnOnce(&Path, &Path) -> io::Result<()>) -> Result<PathBuf> {
        publish(&self.temporary.path, &self.destination)?;
        Ok(self.destination.clone())
    }
}

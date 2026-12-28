//! Fast library refresh only needs the metadata near the start of a FictionBook.
//! The book is still hashed in full. Opening it validates the entire XML and ZIP.
use super::{IdentifiedFile, fb2};
use crate::state::LibraryMetadata;
use epub_stream::{
    ZipLimits,
    zip::{StreamingZip, ZipError},
};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};

const PREFIX: usize = 32 * 1024;
const ZIP_READ_BUDGET: usize = 128 * 1024;

impl IdentifiedFile {
    pub(crate) fn preview(&mut self, path: &Path) -> Option<LibraryMetadata> {
        preview(path, &mut self.file, &self.id)
    }
}

pub(crate) fn preview(path: &Path, file: &mut File, id: &str) -> Option<LibraryMetadata> {
    let ext = path.extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("opub") {
        let result = super::opub::preview(file, path, id);
        file.rewind().ok()?;
        return result.ok();
    }
    let raw = ext.eq_ignore_ascii_case("fb2");
    let zipped =
        ext.eq_ignore_ascii_case("fbz") || ext.eq_ignore_ascii_case("zip") && super::is_book(path);
    if !raw && !zipped {
        return None;
    }
    file.rewind().ok()?;
    let result = if raw {
        plain_prefix(file)
    } else {
        archive_prefix(file, PREFIX)
    };
    file.rewind().ok()?;
    let (bytes, complete) = result?;
    fb2::preview(&bytes, path, id, complete)
}

fn plain_prefix(file: &mut File) -> Option<(Vec<u8>, bool)> {
    let len = usize::try_from(file.metadata().ok()?.len()).ok()?;
    if len > fb2::MAX_FILE {
        return None;
    }
    let mut bytes = vec![0; len.min(PREFIX)];
    file.read_exact(&mut bytes).ok()?;
    Some((bytes, len <= PREFIX))
}

// Count all compressed bytes and directory reads, even across seeks. An
// unusual archive that needs more passes falls back to the normal reader.
struct Budget<'a> {
    file: &'a mut File,
    left: usize,
}

impl Read for Budget<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.left.min(buf.len());
        let got = self.file.read(&mut buf[..n])?;
        self.left -= got;
        Ok(got)
    }
}
impl Seek for Budget<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.file.seek(pos)
    }
}

// Only a deliberate stop at the prefix boundary counts as success. A real
// I/O error or a failed CRC on an entry read to the end is never accepted.
struct Prefix<'a> {
    out: &'a mut [u8],
    stopped: bool,
}

impl Write for Prefix<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.out.is_empty() && !bytes.is_empty() {
            self.stopped = true;
            return Err(io::ErrorKind::WriteZero.into());
        }
        self.out.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn archive_prefix(file: &mut File, cap: usize) -> Option<(Vec<u8>, bool)> {
    let input = Budget {
        file,
        left: ZIP_READ_BUDGET,
    };
    let limits = ZipLimits::new(fb2::MAX_FILE, 64).with_strict(true);
    let mut zip = StreamingZip::new_with_limits(input, Some(limits)).ok()?;
    let entry = fb2::archive_entry(&zip).ok()?;
    let size = usize::try_from(entry.uncompressed_size).ok()?;
    let mut bytes = vec![0; size.min(cap)];
    let mut prefix = Prefix {
        out: &mut bytes,
        stopped: false,
    };
    match zip.read_file_to_writer(&entry, &mut prefix) {
        Ok(_) => Some((bytes, true)),
        Err(ZipError::IoError) if prefix.stopped => Some((bytes, false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, Write};

    const SHORT: &[u8] = include_bytes!("../../../../tests/fixtures/russian.fb2.zip");
    const HEAD: &str = "<FictionBook><description><title-info><book-title>Снег</book-title>\
                       <lang>ru</lang></title-info></description><body><p>Текст</p>";
    const TAIL: &str = "</body></FictionBook>";

    #[test]
    fn zip_prefix_stops_only_at_the_requested_limit() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(SHORT).unwrap();
        let (bytes, complete) = archive_prefix(&mut file, 29).unwrap();
        assert_eq!(bytes.len(), 29);
        assert!(!complete);
        let (whole, complete) = archive_prefix(&mut file, PREFIX).unwrap();
        assert!(complete);
        assert_eq!(bytes, whole[..bytes.len()]);
        // A corrupt CRC at the exact boundary is still a failure.
        let crc = SHORT.windows(4).position(|w| w == b"PK\x01\x02").unwrap() + 16;
        file.seek(SeekFrom::Start(crc as u64)).unwrap();
        file.write_all(&[SHORT[crc] ^ 1]).unwrap();
        assert!(archive_prefix(&mut file, whole.len()).is_none());
    }

    #[test]
    fn scans_an_archive_in_memory_and_restores_the_file_position() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(SHORT).unwrap();
        let metadata = preview(Path::new("книга.FB2.ZIP"), &mut file, "identity").unwrap();
        assert_eq!(metadata.title, "Елка");
        assert_eq!(metadata.id, "identity");
        assert_eq!(file.stream_position().unwrap(), 0);
        assert!(preview(Path::new("книга.zip"), &mut file, "identity").is_none());
    }

    #[test]
    fn damaged_small_zip_or_xml_cannot_be_advertised_as_a_book() {
        let mut damaged = SHORT.to_vec();
        let directory = damaged.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        damaged[directory + 16] ^= 1; // CRC in the central directory.
        for (name, bytes) in [
            ("bad.fbz", &damaged[..]),
            ("bad.fb2", HEAD.as_bytes()),
            (
                "bad.fb2",
                b"<FictionBook><body><p>Missing metadata</p></body></FictionBook>",
            ),
        ] {
            let mut file = tempfile::tempfile().unwrap();
            file.write_all(bytes).unwrap();
            assert!(preview(Path::new(name), &mut file, "identity").is_none());
            assert_eq!(file.stream_position().unwrap(), 0);
        }
    }

    #[test]
    fn reads_visible_text_from_a_large_book_without_needing_its_end() {
        let mut file = tempfile::tempfile().unwrap();
        write!(file, "{HEAD}<p>{}</p>{TAIL}", "раз ".repeat(20000)).unwrap();
        let metadata = preview(Path::new("книга.FB2"), &mut file, "identity").unwrap();
        assert_eq!(metadata.title, "Снег");
        assert_eq!(metadata.language, "ru");
        assert_eq!(file.stream_position().unwrap(), 0);
    }

    #[test]
    fn empty_title_uses_the_same_file_stem_as_opening_the_book() {
        let mut file = tempfile::tempfile().unwrap();
        let head = HEAD.replace("Снег", "");
        write!(file, "{head}<p>{}</p>{TAIL}", "раз ".repeat(20000)).unwrap();
        let metadata = preview(Path::new("Вступительный взнос.fb2"), &mut file, "id").unwrap();
        assert_eq!(metadata.title, "Вступительный взнос");
        assert_eq!(metadata.language, "ru");
    }

    #[test]
    fn language_sample_extends_past_a_latin_heading() {
        let mut file = tempfile::tempfile().unwrap();
        let head = HEAD
            .replace("<lang>ru</lang>", "")
            .replace("Текст", "Part I");
        write!(
            file,
            "{head}{}{TAIL}",
            "<p>Снег ложится на землю.</p>".repeat(2000)
        )
        .unwrap();
        let metadata = preview(Path::new("снег.fb2"), &mut file, "id").unwrap();
        assert_eq!(metadata.language, "ru");
    }
}

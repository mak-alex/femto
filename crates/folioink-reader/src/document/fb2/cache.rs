//! One unpacked ZIP with a bounded section index appended after the XML.
//! Recheck the original ZIP entry's CRC before using the expanded bytes.
use super::*;
use serde::{Deserialize, Deserializer, Serializer};
use std::io::Write;

const MAGIC: &[u8; 8] = b"FOLIOFB1";
const MAX_INDEX: u64 = 128 * 1024;

pub(super) fn serialize<S: Serializer>(
    enc: &&'static Encoding,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(enc.name())
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<&'static Encoding, D::Error> {
    Encoding::for_label(String::deserialize(d)?.as_bytes())
        .filter(|e| e.is_ascii_compatible())
        .ok_or_else(|| serde::de::Error::custom("invalid FB2 encoding"))
}

fn valid(index: &Index, size: u64) -> bool {
    let count = index.parts.len();
    (1..=MAX_PARTS).contains(&count)
        && index.first_note.is_none_or(|n| (1..=count).contains(&n))
        && index
            .parts
            .iter()
            .all(|r| r.start < r.end && r.end <= size && r.end - r.start <= 1024 * 1024)
        && index.parts.windows(2).all(|w| w[0].end <= w[1].start)
        && index.ids.len() <= 16384
        && index.ids.values().all(|&i| i <= count)
        && index.images.len() <= 2048
        && index
            .images
            .values()
            .all(|r| r.start <= r.end && r.end <= size)
        && index.contents.len() <= MAX_PARTS
        && index.contents.iter().all(|c| {
            c.depth <= 96
                && c.title.len() <= MAX_LABEL
                && c.base.is_empty()
                && c.href
                    .strip_prefix("fb2-")
                    .and_then(|s| s.parse::<usize>().ok())
                    .is_some_and(|i| i <= count)
        })
        && index.tags.valid()
}

pub(super) fn load(file: &mut File, id: &str, size: u64, crc: u32) -> Option<Index> {
    let index = read_index(file, id, size, crc)?;
    file.rewind().ok()?;
    (checksum(file, size).ok()? == crc).then_some(index)
}

// With the full directory and its checksum validated, check each XML block
// as it is requested. A legacy index still needs a full read to validate.
#[cfg(any(test, target_os = "espidf"))]
pub(super) fn quick(file: &mut File, id: &str, size: u64, crc: u32) -> Option<Index> {
    let index = read_index(file, id, size, crc)?;
    index.checks.as_ref()?.matches(size, crc).then_some(index)
}

fn read_index(file: &mut File, id: &str, size: u64, crc: u32) -> Option<Index> {
    if size > MAX_FILE as u64 || crc == 0 {
        return None;
    }
    let length = file.metadata().ok()?.len().checked_sub(size + 12)?;
    if length > MAX_INDEX {
        return None;
    }
    file.seek(SeekFrom::Start(size)).ok()?;
    let mut bytes = vec![0; length as usize];
    let mut tail = [0; 12];
    file.read_exact(&mut bytes).ok()?;
    file.read_exact(&mut tail).ok()?;
    if &tail[4..] != MAGIC || tail[..4] != crc32fast::hash(&bytes).to_le_bytes() {
        return None;
    }
    let (key, index): (String, Index) = serde_json::from_slice(&bytes).ok()?;
    if key != id || !valid(&index, size) {
        return None;
    }
    Some(index)
}

#[inline(never)]
fn checksum(file: &mut File, mut left: u64) -> std::io::Result<u32> {
    let mut buf = SectorBuffer([0; 8192]);
    let mut hasher = crc32fast::Hasher::new();
    while left != 0 {
        let count = left.min(buf.0.len() as u64) as usize;
        file.read_exact(&mut buf.0[..count])?;
        hasher.update(&buf.0[..count]);
        left -= count as u64;
    }
    Ok(hasher.finalize())
}

pub(super) fn save(file: &mut File, id: &str, index: &Index) -> Option<()> {
    let bytes = crate::library_cache::encode_bounded((id, index), MAX_INDEX as usize).ok()?;
    file.seek(SeekFrom::End(0)).ok()?;
    file.write_all(&bytes).ok()?;
    file.write_all(&crc32fast::hash(&bytes).to_le_bytes())
        .ok()?;
    file.write_all(MAGIC).ok()?;
    file.sync_all().ok()
}

#[cfg(target_os = "espidf")]
pub(super) const PATH: &str = "/sdcard/folioink/.index/last-fb2.cache";

#[cfg(target_os = "espidf")]
static OCCUPIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "espidf")]
pub(super) struct Slot;

#[cfg(target_os = "espidf")]
impl Slot {
    pub(super) fn acquire() -> Option<Self> {
        use std::sync::atomic::Ordering;
        OCCUPIED
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self)
    }
}

#[cfg(target_os = "espidf")]
impl Drop for Slot {
    fn drop(&mut self) {
        OCCUPIED.store(false, std::sync::atomic::Ordering::Release);
    }
}

// Do not overwrite an unrelated file, even at our reserved path.
#[cfg(any(test, target_os = "espidf"))]
pub(super) fn discard(path: &Path) {
    if let Ok(mut file) = File::open(path) {
        let mut end = [0; 8];
        if file.seek(SeekFrom::End(-8)).is_ok()
            && file.read_exact(&mut end).is_ok()
            && &end == MAGIC
        {
            drop(file);
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(not(target_os = "espidf"))]
/// Create a validated Picco archive cache alongside a desktop staging library.
/// The original archive is still required on the card. Existing files are preserved.
pub fn prepare_picco_archive(source: &Path, target: &Path) -> Result<()> {
    if target.try_exists()? {
        return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into());
    }
    let mut hashing = super::super::FileHash::new(File::open(source)?);
    let mut book = loop {
        if let Some(book) = hashing.step()? {
            break book;
        }
    };
    book.file.rewind()?;
    let limits = ZipLimits::new(MAX_FILE, 64).with_strict(true);
    let mut zip = StreamingZip::new_with_limits(book.file, Some(limits)).map_err(invalid)?;
    let entry = archive_entry(&zip)?;
    if !(1024 * 1024..=MAX_FILE as u64).contains(&entry.uncompressed_size) || entry.crc32 == 0 {
        return Err(invalid(
            "cache requires a 1–128 MiB FB2 with a ZIP checksum",
        ));
    }
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let file = temp.as_file_mut();
    extract(&mut zip, &entry, file)?;
    file.rewind()?;
    let index = progressive::index_file(file, Some(&entry), None)?;
    save(file, &book.id, &index).ok_or_else(|| invalid("could not write bounded archive index"))?;
    load(file, &book.id, entry.uncompressed_size, entry.crc32)
        .ok_or_else(|| invalid("archive cache verification failed"))?;
    temp.persist_noclobber(target).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const BOOK: &[u8] = b"<FictionBook><body><section><title><p>Test</p></title><p>OK</p></section></body></FictionBook>";
    #[test]
    fn discard_keeps_foreign_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("last-fb2.cache");
        std::fs::write(&path, b"user content").unwrap();
        discard(&path);
        assert_eq!(std::fs::read(&path).unwrap(), b"user content");
        std::fs::write(&path, MAGIC).unwrap();
        discard(&path);
        assert!(!path.exists());
    }

    #[test]
    fn cached_archive_checks_identity_xml_and_index_before_reuse() {
        let mut file = tempfile::tempfile().unwrap();
        let original = Index::read(BOOK, false).unwrap();
        file.write_all(BOOK).unwrap();
        save(&mut file, "id", &original).unwrap();
        let size = BOOK.len() as u64;
        let crc = crc32fast::hash(BOOK);
        let recovered = load(&mut file, "id", size, crc).unwrap();
        assert_eq!(original.parts, recovered.parts);
        assert_eq!(recovered.contents[0].title, "Test");
        assert!(load(&mut file, "other", size, crc).is_none());
        assert!(load(&mut file, "id", size - 1, crc).is_none());
        assert!(load(&mut file, "id", size, crc ^ 1).is_none());
        file.rewind().unwrap();
        file.write_all(b"!").unwrap();
        assert!(load(&mut file, "id", size, crc).is_none());
        file.rewind().unwrap();
        file.write_all(BOOK).unwrap();
        file.write_all(b"!").unwrap();
        assert!(load(&mut file, "id", size, crc).is_none());
        file.set_len(size).unwrap();
        assert!(load(&mut file, "id", size, crc).is_none());
    }

    #[test]
    fn invalid_cached_section_ranges_are_rejected_even_with_correct_crc() {
        let mut file = tempfile::tempfile().unwrap();
        let mut index = Index::read(BOOK, false).unwrap();
        index.parts[0].end = u64::MAX;
        file.write_all(BOOK).unwrap();
        save(&mut file, "id", &index).unwrap();
        assert!(load(&mut file, "id", BOOK.len() as u64, crc32fast::hash(BOOK)).is_none());
    }

    #[test]
    fn cached_archive_restores_the_same_section_offsets() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/russian.fb2.zip"
        );
        let limits = ZipLimits::new(MAX_FILE, 64).with_strict(true);
        let mut zip =
            StreamingZip::new_with_limits(File::open(path).unwrap(), Some(limits)).unwrap();
        let entry = archive_entry(&zip).unwrap();
        let mut file = tempfile::tempfile().unwrap();
        extract(&mut zip, &entry, &mut file).unwrap();
        file.rewind().unwrap();
        let index = Index::read(&mut file, false).unwrap();
        save(&mut file, "id", &index).unwrap();
        let found = load(&mut file, "id", entry.uncompressed_size, entry.crc32).unwrap();
        assert_eq!(index.parts, found.parts);
    }

    #[test]
    fn desktop_preparation_does_not_publish_small_books_or_overwrite_files() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("last-fb2.cache");
        let book = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/russian.fb2.zip"
        ));
        assert!(prepare_picco_archive(book, &output).is_err());
        assert!(!output.exists());
        std::fs::write(&output, b"mine").unwrap();
        assert!(prepare_picco_archive(book, &output).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"mine");
    }
}

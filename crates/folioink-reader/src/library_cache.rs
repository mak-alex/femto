//! Disposable metadata index with cheap warm-open stamps and explicit hash verification.
use crate::{
    Error, Result,
    state::{LibraryEntry, LibraryMetadata, atomic_write},
};
use serde::{Deserialize, Serialize, Serializer, ser::SerializeSeq};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Index {
    version: u32,
    root: PathBuf,
    entries: Vec<CachedEntry>,
}
#[derive(Deserialize)]
struct CachedEntry {
    path: PathBuf,
    metadata: LibraryMetadata,
    stamp: Option<FileStamp>,
    #[serde(default)]
    catalog: Catalog,
}

/// Older entries can still populate the menu until the next refresh. A
/// title-info preview is enough for browsing but never for full verification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Catalog {
    #[default]
    Legacy,
    Preview,
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Status {
    stamp: Option<FileStamp>,
    catalog: Catalog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileStamp {
    size: u64,
    modified_seconds: u64,
    modified_nanos: u32,
}
impl FileStamp {
    pub(crate) fn for_book(file: &File, path: &Path) -> Option<Self> {
        if cfg!(target_os = "espidf") {
            Self::for_fat(file, path)
        } else {
            Self::read(file)
        }
    }

    fn for_fat(file: &File, path: &Path) -> Option<Self> {
        // ESP-IDF FAT fstat always reports mtime = 0. Use the same FAT
        // directory timestamp as DirEntry::metadata on a warm refresh.
        let stamp = Self::from_metadata(&std::fs::metadata(path).ok()?)?;
        (stamp.modified_seconds != 0 && file.metadata().ok()?.len() == stamp.size).then_some(stamp)
    }

    pub(crate) fn read(file: &File) -> Option<Self> {
        Self::from_metadata(&file.metadata().ok()?)
    }
    fn from_metadata(metadata: &std::fs::Metadata) -> Option<Self> {
        if !metadata.is_file() {
            return None;
        }
        let modified = metadata
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        Some(Self {
            size: metadata.len(),
            modified_seconds: modified.as_secs(),
            modified_nanos: modified.subsec_nanos(),
        })
    }
}
#[derive(Serialize)]
struct SavedEntry<'a> {
    path: &'a Path,
    metadata: &'a LibraryMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<&'a FileStamp>,
    catalog: Catalog,
}
#[derive(Serialize)]
struct SavedIndex<'a> {
    version: u32,
    root: &'a Path,
    entries: SavedEntries<'a>,
}
enum EntrySource<'a> {
    Slice(&'a [LibraryEntry]),
    Map(&'a BTreeMap<PathBuf, LibraryMetadata>),
}
struct SavedEntries<'a> {
    source: EntrySource<'a>,
    status: &'a BTreeMap<PathBuf, Status>,
}
impl Serialize for SavedEntries<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let len = match self.source {
            EntrySource::Slice(entries) => entries.len(),
            EntrySource::Map(entries) => entries.len(),
        };
        let mut seq = serializer.serialize_seq(Some(len))?;
        match self.source {
            EntrySource::Slice(entries) => {
                for entry in entries {
                    seq.serialize_element(&SavedEntry {
                        path: &entry.path,
                        metadata: &entry.metadata,
                        stamp: self.status[&entry.path].stamp.as_ref(),
                        catalog: self.status[&entry.path].catalog,
                    })?;
                }
            }
            EntrySource::Map(entries) => {
                for (path, metadata) in entries {
                    seq.serialize_element(&SavedEntry {
                        path,
                        metadata,
                        stamp: self.status[path].stamp.as_ref(),
                        catalog: self.status[path].catalog,
                    })?;
                }
            }
        }
        seq.end()
    }
}
struct BoundedBytes {
    bytes: Vec<u8>,
    max: usize,
}
pub(crate) fn encode_bounded(value: impl Serialize, max: usize) -> Result<Vec<u8>> {
    let mut output = BoundedBytes {
        bytes: Vec::new(),
        max,
    };
    serde_json::to_writer(&mut output, &value)?;
    Ok(output.bytes)
}
impl Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.max.saturating_sub(self.bytes.len()) {
            return Err(std::io::Error::other("library cache bytes"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub(crate) struct OpenedBook {
    pub(crate) path: PathBuf,
    pub(crate) file: File,
    pub(crate) identity: Option<(String, FileStamp)>,
}

pub(crate) struct Cache {
    path: PathBuf,
    root: PathBuf,
    entries: BTreeMap<PathBuf, LibraryMetadata>,
    status: BTreeMap<PathBuf, Status>,
    limit: usize,
    loaded: bool,
    changed: bool,
}
impl Cache {
    pub(crate) fn open(root: &Path, limit: usize) -> (Self, Option<String>) {
        let mut cache = Self {
            path: root.join(".folioink-library-cache.json"),
            root: root.to_owned(),
            entries: BTreeMap::new(),
            status: BTreeMap::new(),
            limit,
            loaded: false,
            changed: false,
        };
        let result = cache.load();
        (
            cache,
            result.err().map(|e| format!("library cache ignored: {e}")),
        )
    }
    fn load(&mut self) -> Result<()> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let max = (self.limit * 4096 + 1024).min(4 * 1024 * 1024);
        let mut bytes = Vec::new();
        file.take(max as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > max {
            return Err(Error::Limit("library cache bytes"));
        }
        let index: Index = serde_json::from_slice(&bytes)?;
        if !matches!(index.version, 1 | 2)
            || index.root != self.root
            || index.entries.len() > self.limit
        {
            return Err(Error::Document(
                "library cache version, root, or count".into(),
            ));
        }
        let mut entries = BTreeMap::new();
        let mut status = BTreeMap::new();
        for cached in index.entries {
            let entry = LibraryEntry {
                path: cached.path,
                metadata: cached.metadata,
            };
            let saved = if index.version == 2 {
                Status {
                    stamp: cached.stamp,
                    catalog: cached.catalog,
                }
            } else {
                Status::default()
            };
            status.insert(entry.path.clone(), saved);
            if !valid(&entry)
                || !safe_path(&self.root, &entry.path)
                || entries.insert(entry.path, entry.metadata).is_some()
            {
                return Err(Error::Document("library cache entry".into()));
            }
        }
        self.entries = entries;
        self.status = status;
        self.loaded = true;
        self.changed = index.version != 2;
        Ok(())
    }
    pub(crate) fn into_snapshot(self) -> crate::state::Library {
        let mut entries: Vec<_> = self
            .entries
            .into_iter()
            .map(|(path, metadata)| LibraryEntry { path, metadata })
            .collect();
        entries.sort_by_cached_key(|entry| crate::state::library_key(&entry.metadata.title));
        crate::state::Library {
            entries,
            ..Default::default()
        }
    }

    pub(crate) fn remember(&mut self, path: &Path, stamp: Option<FileStamp>, catalog: Catalog) {
        let status = Status { stamp, catalog };
        if self.status.get(path) != Some(&status) {
            self.changed = true;
            self.status.insert(path.to_owned(), status);
        }
    }

    /// For a quick directory refresh only. Unknown timestamps fall back to
    /// hashing and a full scan never consults this shortcut.
    pub(crate) fn unchanged(
        &self,
        path: &Path,
        entry: &std::fs::DirEntry,
    ) -> Option<LibraryMetadata> {
        let status = self.status.get(path)?;
        let stamp = status.stamp?;
        if status.catalog == Catalog::Legacy
            || FileStamp::from_metadata(&entry.metadata().ok()?)? != stamp
        {
            return None;
        }
        self.entries.get(path).cloned()
    }

    pub(crate) fn open_book(root: &Path, path: &Path, limit: usize) -> Result<OpenedBook> {
        let root = root.canonicalize()?;
        // Validate the actual target before opening. Only Picco can include
        // other books on the card in the read-only portion of the library.
        let path = path.canonicalize()?;
        if !safe_path(&root, &path) {
            return Err(Error::Document("book is outside library root".into()));
        }
        if !std::fs::metadata(&path)?.is_file() {
            return Err(Error::Document("book is not a regular file".into()));
        }
        let file = File::open(&path)?;
        if !file.metadata()?.is_file() {
            return Err(Error::Document("book is not a regular file".into()));
        }
        if !(1..=4096).contains(&limit) {
            return Err(Error::Limit("library limit"));
        }
        let (cache, _) = Self::open(&root, limit);
        let id = FileStamp::for_book(&file, &path).and_then(|stamp| {
            (cache.status.get(&path).and_then(|s| s.stamp) == Some(stamp))
                .then(|| cache.entries.get(&path).map(|m| (m.id.clone(), stamp)))
                .flatten()
        });
        Ok(OpenedBook {
            path,
            file,
            identity: id,
        })
    }

    /// Deletes a book file inside the library and drops it from the cache.
    pub(crate) fn delete_book(root: &Path, path: &Path, limit: usize) -> Result<()> {
        if !(1..=4096).contains(&limit) {
            return Err(Error::Limit("library limit"));
        }
        let root = root.canonicalize()?;
        let path = path.canonicalize()?;
        if !path.starts_with(&root) || !safe_path(&root, &path) {
            return Err(Error::Document("book is outside library root".into()));
        }
        if !std::fs::metadata(&path)?.is_file() {
            return Err(Error::Document("book is not a regular file".into()));
        }
        std::fs::remove_file(&path)?;
        #[cfg(target_os = "espidf")]
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("fbz"))
        {
            crate::document::discard_archive();
        }
        let (mut cache, _) = Self::open(&root, limit);
        if cache.entries.remove(&path).is_some() {
            cache.status.remove(&path);
            cache.write(EntrySource::Map(&cache.entries))?;
        }
        Ok(())
    }

    pub(crate) fn record_open(
        root: &Path,
        path: &Path,
        metadata: &crate::document::Metadata,
        stamp: Option<FileStamp>,
        limit: usize,
    ) -> Result<()> {
        if !(1..=4096).contains(&limit) {
            return Err(Error::Limit("library limit"));
        }
        let root = root.canonicalize()?;
        if !safe_path(&root, path) {
            return Err(Error::Document("book is outside library root".into()));
        }
        let (mut cache, _) = Self::open(&root, limit);
        if !cache.entries.contains_key(path) && cache.entries.len() == limit {
            // Eviction affects only metadata. Retain the selected book for resume.
            if let Some((evicted, _)) = cache.entries.pop_first() {
                cache.status.remove(&evicted);
            }
            cache.changed = true;
        }
        let metadata = LibraryMetadata::from_document(metadata);
        if cache.entries.get(path) != Some(&metadata) {
            cache.entries.insert(path.to_owned(), metadata);
            cache.changed = true;
        }
        cache.remember(path, stamp, Catalog::Full);
        if cache.loaded && !cache.changed {
            return Ok(());
        }
        cache.write(EntrySource::Map(&cache.entries))
    }

    pub(crate) fn get(
        &self,
        path: &Path,
        digest: &str,
        preview: bool,
    ) -> Option<(LibraryMetadata, Catalog)> {
        let catalog = self.status.get(path)?.catalog;
        if catalog == Catalog::Full || (preview && catalog == Catalog::Preview) {
            let metadata = self.entries.get(path).filter(|meta| meta.id == digest)?;
            Some((metadata.clone(), catalog))
        } else {
            None
        }
    }
    pub(crate) fn resume_hint(&self, state: &crate::state::ReaderState) -> Option<PathBuf> {
        let mut candidates: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(path, metadata)| Some((state.books.get(&metadata.id)?.last_opened, path)))
            .collect();
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        candidates.into_iter().find_map(|(_, path)| {
            let path = path.canonicalize().ok()?;
            if !safe_path(&self.root, &path) || !path.is_file() {
                return None;
            }
            Some(path)
        })
    }
    pub(crate) fn save(&self, entries: &[LibraryEntry]) -> Result<()> {
        if self.loaded
            && !self.changed
            && entries.len() == self.entries.len()
            && entries
                .iter()
                .all(|entry| self.entries.get(&entry.path) == Some(&entry.metadata))
        {
            return Ok(());
        }
        if entries.len() > self.limit
            || entries
                .iter()
                .any(|entry| !valid(entry) || !safe_path(&self.root, &entry.path))
        {
            return Err(Error::Limit("library cache entries"));
        }
        self.write(EntrySource::Slice(entries))
    }
    fn write(&self, source: EntrySource<'_>) -> Result<()> {
        let bytes = encode_bounded(
            SavedIndex {
                version: 2,
                root: &self.root,
                entries: SavedEntries {
                    source,
                    status: &self.status,
                },
            },
            (self.limit * 4096 + 1024).min(4 * 1024 * 1024),
        )?;
        atomic_write(&self.path, &bytes)
    }
}
fn valid(entry: &LibraryEntry) -> bool {
    entry.path.to_str().is_some_and(|path| path.len() <= 1024)
        && entry.metadata.id.len() == 64
        && entry.metadata.id.bytes().all(|b| b.is_ascii_hexdigit())
        && entry.metadata.title.chars().count() <= 256
        && entry.metadata.author.chars().count() <= 256
        && entry.metadata.language.chars().count() <= 32
        && entry.metadata.tags.valid()
}

pub(crate) fn safe_path(root: &Path, path: &Path) -> bool {
    (path.starts_with(root) || crate::state::card::external_book(root, path))
        && !path.components().any(|part| {
            matches!(
                part,
                std::path::Component::ParentDir | std::path::Component::CurDir
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fat_cache_uses_directory_timestamp_and_checks_open_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.txt");
        std::fs::write(&path, b"read").unwrap();
        // ESP-IDF's fstat reports the correct length, but mtime is always zero.
        let handle = tempfile::tempfile().unwrap();
        handle.set_len(4).unwrap();
        handle.set_modified(std::time::UNIX_EPOCH).unwrap();
        let stamp = FileStamp::from_metadata(&std::fs::metadata(&path).unwrap()).unwrap();
        assert_eq!(FileStamp::for_fat(&handle, &path), Some(stamp));
        handle.set_len(5).unwrap();
        assert_eq!(FileStamp::for_fat(&handle, &path), None);
        handle.set_len(4).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(FileStamp::for_fat(&handle, &path), None);
    }
}

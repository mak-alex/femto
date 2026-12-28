//! Synchronous callers still verify the entire XML. Interactive opens can
//! read complete ranges from a bounded prefix while the worker owns all SD
//! writes. A successful handoff never changes chapter numbers or positions.
use super::*;
use std::{
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const EARLY_BYTES: usize = 192 * 1024;
const BLOCK: usize = 32 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Checks {
    size: u64,
    crc: u32,
    blocks: Vec<u32>,
}

impl Checks {
    #[cfg(any(test, target_os = "espidf"))]
    pub(super) fn matches(&self, size: u64, crc: u32) -> bool {
        self.size == size
            && self.crc == crc
            && self.blocks.len() as u64 == size.div_ceil(BLOCK as u64)
    }

    fn verify(&self, file: &mut File, range: &Range<u64>) -> Result<()> {
        if range.end > self.size || range.start > range.end {
            return Err(invalid("cache range"));
        }
        let start = range.start as usize / BLOCK;
        let end = (range.end as usize).div_ceil(BLOCK);
        let mut bytes = vec![0; BLOCK];
        file.seek(SeekFrom::Start((start * BLOCK) as u64))?;
        for i in start..end {
            let len = BLOCK.min(self.size as usize - i * BLOCK);
            file.read_exact(&mut bytes[..len])?;
            if self.blocks.get(i) != Some(&crc32fast::hash(&bytes[..len])) {
                return Err(invalid("damaged cached XML block"));
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Control {
    cancelled: AtomicBool,
    foreground: AtomicBool,
    processed: AtomicU32,
}

impl Control {
    // Keep SD writes out of first layout, refresh and position saves.
    // Never hold the filesystem lock or any reader state while waiting.
    fn checkpoint(&self) -> io::Result<()> {
        loop {
            if self.cancelled.load(Relaxed) {
                return Err(io::Error::other("FB2 opening cancelled"));
            }
            if !self.foreground.load(Relaxed) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

pub(super) struct Job {
    control: Arc<Control>,
    archive: Option<(u64, u32)>,
    handle: Option<JoinHandle<Result<(Storage, Index)>>>,
    total: u64,
    started: Instant,
}
impl Drop for Job {
    fn drop(&mut self) {
        // A book switch or deep sleep must close the card before unmounting.
        // The worker checks cancellation on every bounded read and write.
        self.control.cancelled.store(true, Relaxed);
        if let Some(worker) = self.handle.take() {
            let _ = worker.join();
        }
    }
}

pub(super) enum Body {
    Complete(Storage),
    Early { bytes: Vec<u8>, job: Option<Job> },
}

impl Body {
    pub(super) fn complete(&self) -> bool {
        matches!(self, Self::Complete(_))
    }

    pub(super) fn range<'a>(
        &'a mut self,
        range: &Range<u64>,
        checks: Option<&Checks>,
    ) -> Result<Box<dyn Read + 'a>> {
        match self {
            Self::Complete(storage) => {
                if let Some(checks) = checks
                    && let Err(error) = checks.verify(&mut storage.file, range)
                {
                    // Discard only our own damaged cache, after closing the
                    // file and before releasing the slot. Reopen can rebuild.
                    #[cfg(target_os = "espidf")]
                    if storage.slot.is_some() && storage.scratch.is_none() {
                        storage.scratch = Some(Scratch(cache::PATH.into()));
                    }
                    return Err(error);
                }
                storage.file.seek(SeekFrom::Start(range.start))?;
                Ok(Box::new((&mut storage.file).take(range.end - range.start)))
            }
            Self::Early { bytes, .. } => Ok(Box::new(
                bytes
                    .get(range.start as usize..range.end as usize)
                    .ok_or_else(|| invalid("incomplete range"))?,
            )),
        }
    }
}

impl Document {
    pub(crate) fn interactive(
        path: &Path,
        mut identified: super::super::IdentifiedFile,
        requested: usize,
    ) -> Result<Self> {
        let ext = path.extension().unwrap_or_default();
        if super::super::is_book(path)
            && (ext.eq_ignore_ascii_case("fb2")
                || ext.eq_ignore_ascii_case("fbz")
                || ext.eq_ignore_ascii_case("zip"))
        {
            identified.file.rewind()?;
            return open(
                path,
                identified.file,
                identified.id,
                !ext.eq_ignore_ascii_case("fb2"),
                Some(requested),
            );
        }
        Self::from_identified(path, identified)
    }

    fn job(&self) -> Option<&Job> {
        let Source::Fb2(book) = &self.source else {
            return None;
        };
        let Body::Early { job, .. } = &book.source else {
            return None;
        };
        job.as_ref()
    }

    pub fn indexing_book(&self) -> bool {
        self.job().is_some()
    }

    /// Reopening our own ZIP would cancel the running index and lose the
    /// exclusive cache slot. Check its directory too, since FAT timestamps
    /// alone can miss a replacement of the same length.
    pub(crate) fn same_archive(
        &self,
        candidate: &mut super::super::IdentifiedFile,
    ) -> Result<Option<bool>> {
        let Source::Fb2(book) = &self.source else {
            return Ok(None);
        };
        let identity = match &book.source {
            Body::Early { job, .. } => job.as_ref().and_then(|job| job.archive),
            // A cache marked for removal following a failed block check
            // must be reopened from the archive.
            #[cfg(target_os = "espidf")]
            Body::Complete(storage) if storage.scratch.is_some() => return Ok(None),
            Body::Complete(_) => book.checks.as_ref().map(|c| (c.size, c.crc)),
        };
        let Some((size, crc)) = identity.filter(|(_, crc)| *crc != 0) else {
            return Ok(None);
        };
        let limits = ZipLimits::new(MAX_FILE, 64).with_strict(true);
        let zip =
            StreamingZip::new_with_limits(&mut candidate.file, Some(limits)).map_err(invalid)?;
        let entry = archive_entry(&zip)?;
        candidate.file.rewind()?;
        Ok(Some(size == entry.uncompressed_size && crc == entry.crc32))
    }

    /// Completed work in bytes, total bytes and elapsed wall time for diagnostics.
    pub fn book_index_progress(&self) -> Option<(u32, u64, Duration)> {
        self.job().map(|job| {
            (
                job.control.processed.load(Relaxed),
                job.total,
                job.started.elapsed(),
            )
        })
    }

    pub fn prioritize_turn(&self) {
        if let Some(job) = self.job() {
            job.control.foreground.store(true, Relaxed);
        }
    }

    pub(crate) fn poll_book_index(&mut self) -> Result<bool> {
        let Source::Fb2(book) = &mut self.source else {
            return Ok(false);
        };
        let Body::Early { job, .. } = &mut book.source else {
            return Ok(false);
        };
        // The frontend polls only between inputs, after it has presented
        // the first page and saved the position on the same FAT volume.
        if let Some(job) = job {
            job.control.foreground.store(false, Relaxed);
        }
        if !job
            .as_ref()
            .and_then(|j| j.handle.as_ref())
            .is_some_and(JoinHandle::is_finished)
        {
            return Ok(false);
        }
        let mut finished = job.take().expect("finished job");
        let (storage, index) = finished
            .handle
            .take()
            .expect("owned handle")
            .join()
            .map_err(|_| invalid("index worker failed"))??;
        if !index.parts.starts_with(&book.parts) || index.enc != book.enc {
            return Err(invalid("book changed while indexing"));
        }
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| invalid("missing path"))?;
        *self = Book::document(
            path,
            self.metadata.id.clone(),
            Body::Complete(storage),
            index,
        )?;
        Ok(true)
    }
}

// The prefix may end midway through a Unicode character. Only ranges that
// end before the cut, at an XML boundary discovered by Index, can be shown.
struct Prefix(Vec<u8>);
impl Write for Prefix {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = data.len().min(EARLY_BYTES - self.0.len());
        self.0.extend_from_slice(&data[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

type Archive = (StreamingZip<File>, CdEntry);

fn early(
    storage: &mut Storage,
    archive: Option<&mut Archive>,
    requested: usize,
) -> Option<(Vec<u8>, Index)> {
    let mut prefix = Prefix(Vec::with_capacity(EARLY_BYTES));
    if let Some((zip, entry)) = archive {
        // A bounded write stops inflation. The full pass resets the inflater
        // and validates the original entry, its real length and its CRC.
        let _ = zip.read_file_to_writer(entry, &mut prefix);
        if prefix.0.len() != EARLY_BYTES {
            return None;
        }
    } else {
        prefix.0.resize(EARLY_BYTES, 0);
        let result = storage.file.read_exact(&mut prefix.0);
        storage.file.rewind().ok()?;
        result.ok()?;
    }
    let index = Index::read_until(prefix.0.as_slice(), false, Some(requested)).ok()?;
    if index.first_note.unwrap_or(index.parts.len()) <= requested {
        return None;
    }
    Some((prefix.0, index))
}

pub(super) fn open(
    path: &Path,
    file: File,
    id: String,
    zipped: bool,
    requested: Option<usize>,
) -> Result<Document> {
    let (mut storage, mut archive, size) = if zipped {
        let limits = ZipLimits::new(MAX_FILE, 64).with_strict(true);
        let zip = StreamingZip::new_with_limits(file, Some(limits)).map_err(invalid)?;
        let entry = archive_entry(&zip)?;
        let size = entry.uncompressed_size;
        if size > MAX_FILE as u64 || entry.compressed_size > MAX_FILE as u64 {
            return Err(Error::Limit("FB2 file size"));
        }
        let (storage, recovered) = Storage::output(&id, &entry, requested.is_some())?;
        if let Some(index) = recovered {
            return Book::document(path, id, Body::Complete(storage), index);
        }
        (storage, Some((zip, entry)), size)
    } else {
        let size = file.metadata()?.len();
        if size > MAX_FILE as u64 {
            return Err(Error::Limit("FB2 file size"));
        }
        (Storage::plain(file), None, size)
    };
    if size >= 1024 * 1024
        && let Some(requested) = requested
        && let Some((bytes, index)) = early(&mut storage, archive.as_mut(), requested)
    {
        let control = Arc::new(Control {
            foreground: AtomicBool::new(true),
            ..Control::default()
        });
        let worker = control.clone();
        let key = id.clone();
        let total = if zipped { size * 2 } else { size };
        let identity = archive.as_ref().map(|(_, entry)| (size, entry.crc32));
        let handle = thread::Builder::new()
            .name("fb2-index".into())
            .stack_size(128 * 1024)
            .spawn(move || finish(storage, archive, &key, Some(&worker)))?;
        let job = Job {
            control,
            archive: identity,
            handle: Some(handle),
            total,
            started: Instant::now(),
        };
        return Book::document(
            path,
            id,
            Body::Early {
                bytes,
                job: Some(job),
            },
            index,
        );
    }
    let (storage, index) = finish(storage, archive, &id, None)?;
    Book::document(path, id, Body::Complete(storage), index)
}

impl Storage {
    fn plain(file: File) -> Self {
        Self {
            file,
            #[cfg(target_os = "espidf")]
            scratch: None,
            #[cfg(target_os = "espidf")]
            slot: None,
        }
    }

    #[cfg(not(target_os = "espidf"))]
    fn output(_: &str, _: &CdEntry, _: bool) -> Result<(Self, Option<Index>)> {
        Ok((Self::plain(tempfile::tempfile()?), None))
    }

    #[cfg(target_os = "espidf")]
    fn output(id: &str, entry: &CdEntry, interactive: bool) -> Result<(Self, Option<Index>)> {
        let cached = Path::new(cache::PATH);
        let mut slot = None;
        if entry.uncompressed_size >= 1024 * 1024
            && entry.crc32 != 0
            && std::fs::create_dir_all(cached.parent().unwrap()).is_ok()
        {
            slot = cache::Slot::acquire();
        }
        if slot.is_some() {
            let load = if interactive {
                cache::quick
            } else {
                cache::load
            };
            if let Ok(mut prior) = File::open(cached)
                && let Some(index) = load(&mut prior, id, entry.uncompressed_size, entry.crc32)
            {
                return Ok((
                    Self {
                        file: prior,
                        slot,
                        scratch: None,
                    },
                    Some(index),
                ));
            }
            cache::discard(cached);
            if cached.try_exists().unwrap_or(true) {
                slot = None;
            }
        }
        // An interrupted extraction must never occupy the published slot.
        let mut number = 0;
        loop {
            let name = std::path::PathBuf::from(format!("/sdcard/folioink/.fb2-{number}.tmp"));
            match File::options()
                .create_new(true)
                .read(true)
                .write(true)
                .open(&name)
            {
                Ok(file) => {
                    return Ok((
                        Self {
                            file,
                            slot,
                            scratch: Some(Scratch(name)),
                        },
                        None,
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && number < 32 => number += 1,
                Err(e) => return Err(e.into()),
            }
        }
    }
}

struct Sink<'a> {
    file: &'a mut File,
    control: Option<&'a Control>,
}

impl Write for Sink<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if let Some(control) = self.control {
            control.checkpoint()?;
        }
        let n = self.file.write(data)?;
        if let Some(control) = self.control {
            control.processed.fetch_add(n as u32, Relaxed);
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn finish(
    mut storage: Storage,
    mut archive: Option<Archive>,
    _key: &str,
    control: Option<&Control>,
) -> Result<(Storage, Index)> {
    if let Some(control) = control {
        control.checkpoint()?;
    }
    if let Some((zip, entry)) = &mut archive {
        extract(
            zip,
            entry,
            &mut Sink {
                file: &mut storage.file,
                control,
            },
        )?;
    }
    storage.file.rewind()?;
    let index = index_file(&mut storage.file, archive.as_ref().map(|(_, e)| e), control)?;
    if let Some(control) = control {
        control.checkpoint()?;
    }
    #[cfg(target_os = "espidf")]
    if storage.slot.is_some()
        && cache::save(&mut storage.file, _key, &index).is_some()
        && let Some(temp) = storage.scratch.as_mut()
    {
        // FatFs requires closing the source before renaming. A failed
        // publication still permits reading from the temporary file.
        drop(storage.file);
        let target = Path::new(cache::PATH);
        if matches!(target.try_exists(), Ok(false)) && std::fs::rename(&temp.0, target).is_ok() {
            temp.0.clear();
            storage.scratch = None;
            storage.file = File::open(target)?;
        } else {
            storage.file = File::open(&temp.0)?;
        }
    }
    Ok((storage, index))
}

// Compute block checksums during the XML pass, without a third pass over SD.
struct Tracking<'a, R> {
    inner: R,
    control: Option<&'a Control>,
    checks: Option<Checks>,
    hasher: crc32fast::Hasher,
    used: usize,
}

impl<R: Read> Read for Tracking<'_, R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if let Some(control) = self.control {
            control.checkpoint()?;
        }
        let n = self.inner.read(output)?;
        if let Some(control) = self.control {
            control.processed.fetch_add(n as u32, Relaxed);
        }
        if let Some(checks) = &mut self.checks {
            let mut rest = &output[..n];
            while !rest.is_empty() {
                let len = rest.len().min(BLOCK - self.used);
                self.hasher.update(&rest[..len]);
                rest = &rest[len..];
                self.used += len;
                if self.used == BLOCK {
                    checks.blocks.push(
                        std::mem::replace(&mut self.hasher, crc32fast::Hasher::new()).finalize(),
                    );
                    self.used = 0;
                }
            }
        }
        Ok(n)
    }
}

pub(super) fn index_file(
    file: &mut File,
    entry: Option<&CdEntry>,
    control: Option<&Control>,
) -> Result<Index> {
    #[cfg(target_os = "espidf")]
    let input = CardReader(file);
    #[cfg(not(target_os = "espidf"))]
    let input = file;
    let mut tracked = Tracking {
        inner: input,
        control,
        checks: entry.map(|e| Checks {
            size: e.uncompressed_size,
            crc: e.crc32,
            blocks: Vec::new(),
        }),
        hasher: crc32fast::Hasher::new(),
        used: 0,
    };
    let mut index = Index::read(&mut tracked, false)?;
    if tracked.used != 0
        && let Some(checks) = &mut tracked.checks
    {
        checks.blocks.push(tracked.hasher.finalize());
    }
    index.checks = tracked.checks;
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn quick_cache_checks_only_requested_blocks_and_rejects_corruption() {
        let (_dir, path) = volume(true);
        let xml = std::fs::read(path).unwrap();
        let mut storage = Storage::plain(tempfile::tempfile().unwrap());
        let file = &mut storage.file;
        file.write_all(&xml).unwrap();
        file.rewind().unwrap();
        let entry = CdEntry {
            uncompressed_size: xml.len() as u64,
            crc32: crc32fast::hash(&xml),
            compressed_size: 0,
            method: 0,
            local_header_offset: 0,
            filename: "book.fb2".into(),
        };
        let index = index_file(file, Some(&entry), None).unwrap();
        cache::save(file, "id", &index).unwrap();
        assert!(cache::quick(file, "other", entry.uncompressed_size, entry.crc32).is_none());
        assert!(cache::quick(file, "id", entry.uncompressed_size, entry.crc32 ^ 1).is_none());
        let loaded = cache::quick(file, "id", entry.uncompressed_size, entry.crc32).unwrap();
        let checks = loaded.checks.as_ref().unwrap();
        file.seek(SeekFrom::Start(BLOCK as u64 + 100)).unwrap();
        file.write_all(b"!").unwrap();
        checks.verify(file, &(0..10)).unwrap();
        assert!(checks.verify(file, &(0..BLOCK as u64 + 1)).is_err());
        checks
            .verify(file, &(xml.len() as u64 - 8..xml.len() as u64))
            .unwrap();
    }

    #[test]
    fn short_title_pages_do_not_exhaust_the_readable_prefix() {
        let mut xml = String::from("<FictionBook><body>");
        for _ in 0..5 {
            xml.push_str("<section><p>Титул</p></section>");
        }
        for _ in 0..12 {
            xml.push_str(&format!(
                "<section><p>{}</p></section>",
                "Текст ".repeat(2000)
            ));
        }
        let index = Index::read_until(&xml.as_bytes()[..EARLY_BYTES], false, Some(0)).unwrap();
        assert!(index.parts.last().unwrap().end > 96 * 1024);
    }

    #[test]
    fn opening_leaves_card_free_until_the_first_idle_poll() {
        let (_dir, path) = volume(true);
        let mut doc = open(&path, 0);
        std::thread::sleep(Duration::from_millis(25));
        assert_eq!(doc.book_index_progress().unwrap().0, 0);
        finish(&mut doc).unwrap();
        assert_eq!(doc.document_count(), 50);
    }

    #[test]
    fn cancellation_stops_a_paused_worker() {
        let (_dir, path) = volume(true);
        let doc = open(&path, 0);
        let job = doc.job().unwrap();
        let control = job.control.clone();
        doc.prioritize_turn();
        drop(doc);
        assert!(control.cancelled.load(Relaxed));
        assert!(control.checkpoint().is_err());
    }

    fn volume(valid: bool) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("сборник.fb2");
        let mut f = File::create(&path).unwrap();
        writeln!(f, "<FictionBook><body>").unwrap();
        for i in 0..50 {
            writeln!(
                f,
                "<section><title><p>Глава {i}</p></title><p>{}</p></section>",
                "Текст ".repeat(2100)
            )
            .unwrap();
        }
        if valid {
            writeln!(f, "</body></FictionBook>").unwrap();
        }
        (dir, path)
    }
    fn open(path: &Path, chapter: usize) -> Document {
        Document::interactive(
            path,
            super::super::super::IdentifiedFile::cached(File::open(path).unwrap(), "a".repeat(64)),
            chapter,
        )
        .unwrap()
    }
    fn finish(doc: &mut Document) -> Result<()> {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while doc.indexing_book() {
            doc.poll_book_index()?;
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Ok(())
    }
    #[test]
    fn early_sections_match_full_index_and_resume_never_jumps_to_start() {
        let (_dir, path) = volume(true);
        let mut doc = open(&path, 2);
        assert!(doc.indexing_book());
        assert!((3..50).contains(&doc.document_count()));
        assert!(doc.estimated_progress(2, 1, 1).is_none());
        let early = format!("{:?}", doc.chapter(2).unwrap().blocks);
        finish(&mut doc).unwrap();
        assert_eq!(doc.document_count(), 50);
        assert_eq!(early, format!("{:?}", doc.chapter(2).unwrap().blocks));
        assert_eq!(doc.metadata.contents.len(), 50);
        assert_eq!(doc.metadata.id, "a".repeat(64));
        let mut late = open(&path, 46);
        assert!(late.chapter(46).is_ok());
    }
    #[test]
    fn broken_tail_is_reported_and_does_not_replace_the_readable_prefix() {
        let (_dir, path) = volume(false);
        let mut doc = open(&path, 1);
        assert!(doc.indexing_book());
        assert!(finish(&mut doc).is_err());
        assert!(!doc.indexing_book());
        assert!(doc.chapter(1).is_ok());
        assert!(doc.document_count() < 50);
        assert!(Document::open(path).is_err());
    }
}

//! On-demand chapter streams shared by the page reader and the FB2 parser.
//! A mounted book owns the one inflate dictionary. Switching chapters drops
//! the old stream before asking the ZIP reader to open another one.
use super::{
    File, Path,
    archive::{self, Archive, Member, crc32},
    cache::{Cache, LIMIT},
    epub, extension, file, hash, opub,
};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Format {
    Txt,
    Fb2,
    Epub,
    Opub,
    Zip,
}

impl Format {
    pub fn of(name: &str) -> Self {
        if extension(name, ".fb2") {
            Self::Fb2
        } else if extension(name, ".epub") {
            Self::Epub
        } else if extension(name, ".opub") {
            Self::Opub
        } else if extension(name, ".zip") || extension(name, ".fbz") {
            Self::Zip
        } else {
            Self::Txt
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Txt => "TXT",
            Self::Fb2 => "FB2",
            Self::Zip => "FB2.ZIP",
            Self::Epub => "EPUB",
            Self::Opub => "OPUB",
        }
    }
    pub fn fiction(self) -> bool {
        matches!(self, Self::Fb2 | Self::Zip)
    }
    pub fn chaptered(self) -> bool {
        matches!(self, Self::Epub | Self::Opub)
    }
}

// Both enums live in the statically allocated reader, never on the heap.
#[allow(clippy::large_enum_variant)]
enum Document {
    Epub(epub::Index),
    Opub(opub::Index),
    Zip(Member),
}
#[allow(clippy::large_enum_variant)]
enum Stream {
    Epub(epub::Chapter),
    Opub(opub::Stream),
    Zip(archive::Stream),
}

pub(super) struct Native {
    source: Option<File>,
    doc: Option<Document>,
    cache: Option<Cache>,
    stream: Option<Stream>,
    pub kind: Format,
    pub chapter: u16,
    pub count: u16,
    pub key: u64,
    pub estimate: u32,
}

impl Native {
    pub const fn new() -> Self {
        Self {
            source: None,
            doc: None,
            cache: None,
            stream: None,
            kind: Format::Txt,
            chapter: 0,
            count: 1,
            key: 0,
            estimate: 1,
        }
    }

    pub fn close(&mut self) {
        self.stream = None;
        self.cache = None;
        self.source = None;
        self.doc = None;
        self.count = 1;
        self.chapter = 0;
    }
    pub fn active(&self) -> bool {
        self.source.is_some()
    }

    #[inline(never)]
    pub fn open(&mut self, mut source: File, key: u64, size: u32) -> Option<()> {
        self.key = key;
        self.estimate = size;
        match self.kind {
            Format::Epub => {
                self.doc = Some(Document::Epub(epub::open(&mut source)?));
            }
            Format::Opub => {
                self.doc = Some(Document::Opub(opub::open(&mut source)?));
            }
            Format::Zip => {
                let mut zip = Archive::new(&mut source)?;
                let mut entry = None;
                zip.for_each(|name, item| {
                    if extension(name, ".fb2") && entry.replace(item).is_some() {
                        return None;
                    }
                    Some(())
                })?;
                let entry = entry?;
                self.estimate = entry.size;
                self.key = hash(key, &entry.crc.to_le_bytes());
                self.doc = Some(Document::Zip(entry));
            }
            _ => {}
        }
        self.count = match &self.doc {
            Some(Document::Epub(index)) => index.len(),
            Some(Document::Opub(index)) => index.len(),
            _ => 1,
        };
        if self.count == 0 {
            return None;
        }
        self.source = Some(source);
        Some(())
    }

    pub fn select(&mut self, root: &Path, index: u16) -> Option<()> {
        if index >= self.count {
            return None;
        }
        if self.doc.is_none() || (self.cache.is_some() && self.chapter == index) {
            return Some(());
        }
        self.stream = None;
        self.cache = None;
        self.chapter = index;
        let key = hash(self.key, &index.to_le_bytes());
        let cache = Cache::open(root, key)?;
        if cache.len > 0 {
            file::event(4, self.kind as u32);
        }
        self.cache = Some(cache);
        Some(())
    }

    pub fn len(&self) -> u32 {
        self.cache.as_ref().map_or(self.estimate, |c| c.len)
    }
    pub fn done(&self) -> bool {
        self.cache.as_ref().is_none_or(|c| c.done)
    }

    #[inline(never)]
    fn start(&mut self) -> Option<()> {
        let file = self.source.as_mut()?;
        self.stream = Some(match self.doc.as_ref()? {
            Document::Epub(index) => Stream::Epub(index.reader(file, self.chapter)?),
            Document::Opub(index) => Stream::Opub(index.reader(file, self.chapter)?),
            Document::Zip(entry) => Stream::Zip(Archive::new(file)?.reader(*entry)?),
        });
        if let Some(Stream::Epub(chapter)) = &self.stream {
            self.estimate = chapter.estimate().saturating_mul(u32::from(self.count));
        }
        file::event(5, self.kind as u32);
        Some(())
    }

    // A sequential decoder can be resumed in RAM. On a cold cache hit it
    // stays unopened until the reader asks for the first uncached block.
    // At that point replay only the prefix of this chapter, verifying it
    // before appending. No serialized decoder state is ever trusted.
    pub fn ensure(&mut self, end: u32) -> Option<()> {
        if self.done() || self.len() >= end {
            return Some(());
        }
        let mut skip = 0;
        let mut replay = 0;
        if self.stream.is_none() {
            self.start()?;
            skip = self.len() as usize;
        }
        let cache = self.cache.as_mut()?;
        let target = end.max(cache.len.saturating_add(8192)).min(LIMIT);
        let file = self.source.as_mut()?;
        let stream = self.stream.as_mut()?;
        cache.begin()?;
        let mut buf = [0u8; 1024];
        let mut used = 0;
        while !cache.done && (skip > 0 || cache.len + (used as u32) < target) {
            match stream {
                Stream::Epub(chapter) => {
                    cache.done = !chapter.next(file, |mut bytes| {
                        while !bytes.is_empty() {
                            if skip != 0 {
                                let n = skip.min(bytes.len());
                                replay = crc32(replay, &bytes[..n]);
                                skip -= n;
                                if skip == 0 && replay != cache.crc {
                                    return None;
                                }
                                bytes = &bytes[n..];
                                continue;
                            }
                            let n = bytes.len().min(buf.len() - used);
                            buf[used..used + n].copy_from_slice(&bytes[..n]);
                            used += n;
                            bytes = &bytes[n..];
                            if used == buf.len() {
                                cache.push(&buf)?;
                                used = 0;
                            }
                        }
                        Some(())
                    })?;
                }
                _ => {
                    let n = match stream {
                        Stream::Opub(s) => s.read(file, &mut buf)?,
                        Stream::Zip(s) => s.read(file, &mut buf)?,
                        _ => return None,
                    };
                    if n == 0 {
                        cache.done = true;
                        break;
                    }
                    let ignored = skip.min(n);
                    if ignored != 0 {
                        replay = crc32(replay, &buf[..ignored]);
                        skip -= ignored;
                        if skip == 0 && replay != cache.crc {
                            return None;
                        }
                    }
                    cache.push(&buf[ignored..n])?;
                }
            }
        }
        if skip != 0 {
            return None;
        }
        cache.push(&buf[..used])?;
        if cache.done {
            self.stream = None;
        }
        cache.commit()?;
        if cache.len == LIMIT && !cache.done {
            return None;
        }
        Some(())
    }

    pub fn read(&mut self, at: u32, out: &mut [u8]) -> Option<usize> {
        if self.cache.is_none() {
            let file = self.source.as_mut()?;
            file.seek(at).then_some(())?;
            return Some(file.fill(out));
        }
        let end = at.checked_add(out.len() as u32)?;
        self.ensure(end)?;
        let cache = self.cache.as_mut()?;
        if let Some(n) = cache.read(at, out) {
            return Some(n);
        }
        // Interrupted write or damaged sector. Recreate this prefix once.
        self.cache = self.cache.take()?.reset();
        self.cache.as_ref()?;
        self.stream = None;
        self.ensure(end)?;
        self.cache.as_mut()?.read(at, out)
    }
}

//! FictionBook is one XML stream. Index byte ranges once, then seek to just
//! the section being read. Embedded binary data stays on disk until requested.
use super::{
    Block, BookTags, Chapter, ContentsEntry, Document, DocumentLink, Error, ImageBlock, Locator,
    Metadata, Paragraph, Result, Source, TextAlign, TextIndent, TextStyle, flush, image, plain,
};
use base64::{engine::general_purpose::STANDARD, read::DecoderReader};
use encoding_rs::{Encoding, UTF_8};
use epub_stream::{
    ZipLimits,
    zip::{CdEntry, StreamingZip},
};
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    ops::Range,
    path::Path,
};

mod cache;
mod progressive;
#[cfg(not(target_os = "espidf"))]
pub use cache::prepare_picco_archive;

pub(super) const MAX_FILE: usize = 128 * 1024 * 1024;
const PART_BYTES: u64 = 96 * 1024;
const MAX_TOKEN: u64 = 256 * 1024;
const MAX_PARTS: usize = 4096;
const MAX_LABEL: usize = 1024;

fn invalid(reason: impl std::fmt::Display) -> Error {
    Error::Document(format!("FB2: {reason}"))
}

fn decode<'a>(raw: &'a [u8], enc: &'static Encoding) -> Result<Cow<'a, str>> {
    enc.decode_without_bom_handling_and_without_replacement(raw)
        .ok_or_else(|| invalid("invalid text encoding"))
}

fn attr(tag: &BytesStart<'_>, name: &[u8], enc: &'static Encoding) -> Result<Option<String>> {
    for a in tag.attributes().with_checks(false) {
        let a = a.map_err(invalid)?;
        if a.key.local_name().as_ref() == name {
            if a.value.len() > MAX_LABEL {
                return Err(Error::Limit("FB2 attribute"));
            }
            let raw = decode(&a.value, enc)?;
            return Ok(Some(
                quick_xml::escape::unescape(&raw)
                    .map_err(invalid)?
                    .into_owned(),
            ));
        }
    }
    Ok(None)
}

fn text<'a>(event: &'a Event<'_>, enc: &'static Encoding) -> Result<Cow<'a, str>> {
    match event {
        Event::Text(s) => decode(s, enc),
        Event::CData(s) => decode(s, enc),
        Event::GeneralRef(s) => {
            if let Some(c) = s.resolve_char_ref().map_err(invalid)? {
                Ok(Cow::Owned(c.to_string()))
            } else {
                Ok(Cow::Borrowed(
                    quick_xml::escape::resolve_predefined_entity(&s.decode().map_err(invalid)?)
                        .ok_or_else(|| invalid("unknown entity"))?,
                ))
            }
        }
        _ => Ok(Cow::Borrowed("")),
    }
}

// FAT cannot unlink an open file. On the device close it before removing
// the scratch pathname, including on a failed extraction.
#[cfg(target_os = "espidf")]
struct Scratch(std::path::PathBuf);
#[cfg(target_os = "espidf")]
impl Drop for Scratch {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

#[repr(align(4))]
struct SectorBuffer([u8; 8192]);

#[cfg(target_os = "espidf")]
pub(crate) fn discard_archive() {
    if let Some(_guard) = cache::Slot::acquire() {
        cache::discard(Path::new(cache::PATH));
    }
}

// Keep the output handle ahead of its cleanup guard. FAT rejects unlink
// while the file is open. The worker owns the slot until it hands it back.
struct Storage {
    file: File,
    #[cfg(target_os = "espidf")]
    scratch: Option<Scratch>,
    #[cfg(target_os = "espidf")]
    slot: Option<cache::Slot>,
}

pub(super) struct Book {
    source: progressive::Body,
    checks: Option<progressive::Checks>,
    enc: &'static Encoding,
    parts: Vec<Range<u64>>,
    first_note: usize,
    ids: BTreeMap<String, usize>,
    images: BTreeMap<String, Range<u64>>,
    cover: Option<String>,
}

pub(super) fn archive_entry<F: Read + Seek>(zip: &StreamingZip<F>) -> Result<CdEntry> {
    let mut books = zip.entries().filter(|e| {
        e.filename
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("fb2"))
    });
    let entry = books.next().ok_or_else(|| invalid("archive has no FB2"))?;
    if books.next().is_some() {
        return Err(invalid("archive contains multiple books"));
    }
    Ok(entry.clone())
}

pub(super) fn preview(
    bytes: &[u8],
    path: &Path,
    id: &str,
    complete: bool,
) -> Option<crate::state::LibraryMetadata> {
    let mut index = Index::read(bytes, !complete).ok()?;
    if (index.title.trim().is_empty() && !index.has_language())
        || (!index.visible && index.first_note.unwrap_or(index.parts.len()) == 0)
    {
        return None;
    }
    let metadata = index.take_metadata(path, id.to_owned(), 0);
    Some(crate::state::LibraryMetadata::from_document(&metadata))
}

// The Picco main task stack is in internal RAM. Aligned internal buffers
// let SDMMC transfer multiple sectors per transaction without a bounce buffer.
#[inline(never)]
fn extract(
    zip: &mut StreamingZip<File>,
    entry: &CdEntry,
    out: &mut impl std::io::Write,
) -> Result<()> {
    #[cfg(target_os = "espidf")]
    let (mut src, mut dst) = (SectorBuffer([0; 8192]), SectorBuffer([0; 8192]));
    #[cfg(target_os = "espidf")]
    let (input, output) = (&mut src.0[..], &mut dst.0[..]);
    #[cfg(not(target_os = "espidf"))]
    let (input, output) = (&mut vec![0; 16384][..], &mut vec![0; 32768][..]);
    zip.read_file_to_writer_with_scratch(entry, out, input, output)
        .map_err(invalid)?;
    Ok(())
}

#[cfg(target_os = "espidf")]
struct CardReader<'a>(&'a mut File);

#[cfg(target_os = "espidf")]
impl Read for CardReader<'_> {
    #[inline(never)]
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        let mut buffer = SectorBuffer([0; 8192]);
        let size = output.len().min(buffer.0.len());
        let n = self.0.read(&mut buffer.0[..size])?;
        output[..n].copy_from_slice(&buffer.0[..n]);
        Ok(n)
    }
}

impl Book {
    pub(super) fn open(path: &Path, file: File, id: String, zipped: bool) -> Result<Document> {
        progressive::open(path, file, id, zipped, None)
    }

    fn document(
        path: &Path,
        id: String,
        source: progressive::Body,
        mut index: Index,
    ) -> Result<Document> {
        let first_note = index.first_note.unwrap_or(index.parts.len());
        if first_note == 0 {
            return Err(invalid("no readable body"));
        }
        let metadata = index.take_metadata(path, id, first_note);
        let progress_weights = source.complete().then(|| {
            index.parts[..first_note]
                .iter()
                .map(|r| r.end - r.start)
                .collect()
        });
        let supplemental = (first_note..index.parts.len()).map(href).collect();
        let book = Book {
            source,
            checks: index.checks,
            enc: index.enc,
            parts: index.parts,
            ids: index.ids,
            images: index.images,
            cover: index.cover,
            first_note,
        };
        Ok(Document {
            metadata,
            source: Source::Fb2(Box::new(book)),
            path: Some(path.to_owned()),
            supplemental,
            progress_weights,
        })
    }

    pub(super) fn cover(&mut self, limit: usize) -> Option<Vec<u8>> {
        let id = self.cover.clone()?;
        self.image_with_limit(&id, limit).ok()
    }

    pub(super) fn image(&mut self, id: &str) -> Result<Vec<u8>> {
        self.image_with_limit(id, image::MAX_ENCODED_BYTES)
    }

    fn image_with_limit(&mut self, id: &str, limit: usize) -> Result<Vec<u8>> {
        let range = self
            .images
            .get(id)
            .ok_or_else(|| invalid("unknown image"))?;
        if range.end - range.start > (limit * 2) as u64 {
            return Err(Error::Limit("FB2 image"));
        }
        let length = range.end - range.start;
        let source = Base64Input(self.source.range(range, self.checks.as_ref())?);
        let mut image = Vec::new();
        image
            .try_reserve_exact((length as usize / 4 * 3).min(limit + 1))
            .map_err(|_| Error::Limit("FB2 image memory"))?;
        DecoderReader::new(source, &STANDARD)
            .take(limit as u64 + 1)
            .read_to_end(&mut image)?;
        if image.len() > limit {
            return Err(Error::Limit("FB2 image"));
        }
        Ok(image)
    }

    pub(super) fn chapter(&mut self, chapter: &mut Chapter) -> Result<()> {
        let index = chapter.index;
        let part = self
            .parts
            .get(index)
            .ok_or_else(|| invalid("missing section"))?;
        let mut bytes = vec![0; (part.end - part.start) as usize];
        self.source
            .range(part, self.checks.as_ref())?
            .read_exact(&mut bytes)?;
        let xml = decode(&bytes, self.enc)?;
        render(&xml, chapter, &self.ids, self.first_note)?;
        if index >= self.first_note {
            chapter.notes.push(
                Locator {
                    chapter: index,
                    ..Default::default()
                }..Locator {
                    chapter: index,
                    block: chapter.blocks.len(),
                    byte: 0,
                },
            );
        }
        Ok(())
    }
}

// Ignore line wrapping while decoding. Never hold the encoded and decoded
// versions of a large cover in memory together.
struct Base64Input<R>(R);
impl<R: Read> Read for Base64Input<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let read = self.0.read(buf)?;
            let mut kept = 0;
            for i in 0..read {
                if !buf[i].is_ascii_whitespace() {
                    buf[kept] = buf[i];
                    kept += 1;
                }
            }
            if kept != 0 || read == 0 {
                return Ok(kept);
            }
        }
    }
}

fn href(index: usize) -> String {
    format!("fb2-{index}")
}
fn compact(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Index {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    checks: Option<progressive::Checks>,
    #[serde(with = "cache")]
    enc: &'static Encoding,
    parts: Vec<Range<u64>>,
    first_note: Option<usize>,
    start: u64,
    visible: bool,
    ids: BTreeMap<String, usize>,
    images: BTreeMap<String, Range<u64>>,
    cover: Option<String>,
    title: String,
    tags: BookTags,
    lang: String,
    sample: String,
    contents: Vec<ContentsEntry>,
}

fn append(dst: &mut String, raw: &str) {
    let mut end = raw.len().min(MAX_LABEL - dst.len());
    while !raw.is_char_boundary(end) {
        end -= 1;
    }
    dst.push_str(&raw[..end]);
}

impl Index {
    fn has_language(&self) -> bool {
        !matches!(self.lang.trim(), "" | "und")
    }

    fn take_metadata(&mut self, path: &Path, id: String, chapters: usize) -> Metadata {
        let language = match self.lang.trim() {
            "" | "und" => plain::detect_language(&self.sample).into(),
            lang => lang.chars().take(63).collect(),
        };
        Metadata {
            id,
            title: compact(&self.title),
            author: self.tags.byline(),
            tags: std::mem::take(&mut self.tags),
            language,
            chapters: (0..chapters).map(href).collect(),
            contents: std::mem::take(&mut self.contents),
        }
        .with_filename_fallback(path)
    }

    fn finish(&mut self, end: u64) -> Result<()> {
        if self.visible {
            if self.parts.len() >= MAX_PARTS {
                return Err(Error::Limit("FB2 sections"));
            }
            if end - self.start > 1024 * 1024 {
                return Err(Error::Limit("FB2 paragraph size"));
            }
            self.parts.push(self.start..end);
        }
        self.visible = false;
        self.start = end;
        Ok(())
    }

    fn read(file: impl Read, prefix: bool) -> Result<Self> {
        Self::read_until(file, prefix, None)
    }

    fn read_until(file: impl Read, prefix: bool, early: Option<usize>) -> Result<Self> {
        let mut input = BufReader::with_capacity(16 * 1024, file);
        // quick-xml offsets exclude the BOM. Store physical file offsets.
        let bom = if input.fill_buf()?.starts_with(b"\xef\xbb\xbf") {
            3
        } else {
            0
        };
        let mut xml = Reader::from_reader(input.take(MAX_TOKEN));
        let mut out = Self {
            checks: None,
            enc: UTF_8,
            parts: vec![],
            first_note: None,
            start: 0,
            visible: false,
            ids: BTreeMap::new(),
            images: BTreeMap::new(),
            cover: None,
            title: String::new(),
            tags: BookTags::default(),
            lang: String::new(),
            sample: String::new(),
            contents: vec![],
        };
        let mut stack: Vec<Cow<'static, [u8]>> = Vec::new();
        let mut buf = Vec::new();
        let (mut body, mut info, mut in_author, mut in_title, mut root) =
            (false, false, false, false, false);
        let (mut author, mut heading, mut genre) = (String::new(), String::new(), String::new());
        let mut depth = 0usize;
        let mut missing_images = 0;
        let mut id_bytes = 0usize;
        let mut title_bytes = 0usize;
        loop {
            buf.clear();
            xml.get_mut().set_limit(MAX_TOKEN);
            let before = xml.buffer_position() + bom;
            let event = xml.read_event_into(&mut buf).map_err(invalid)?;
            let after = xml.buffer_position() + bom;
            if xml.get_ref().limit() == 0 {
                return Err(Error::Limit("FB2 XML token"));
            }
            match &event {
                Event::Eof => break,
                Event::DocType(_) => return Err(invalid("DTD unsupported")),
                Event::Decl(d) => {
                    if let Some(label) = d.encoding() {
                        out.enc = Encoding::for_label(&label.map_err(invalid)?)
                            .filter(|e| e.is_ascii_compatible())
                            .ok_or_else(|| invalid("unsupported encoding"))?;
                    }
                }
                Event::Start(tag) | Event::Empty(tag) => {
                    let local = tag.local_name();
                    let name = local.as_ref();
                    let empty = matches!(event, Event::Empty(_));
                    if stack.len() >= 96 || tag.name().as_ref().len() > 128 {
                        return Err(Error::Limit("FB2 XML nesting"));
                    }
                    if stack.is_empty() {
                        if name != b"FictionBook" || root {
                            return Err(invalid("expected FictionBook"));
                        }
                        root = true;
                    }
                    if body && image_marker(name) {
                        // Some exports contain a raw missing-image marker in
                        // a paragraph. It has no closing tag. From here on,
                        // validate end tags against our own stack instead.
                        missing_images += 1;
                        if missing_images > 256 {
                            return Err(Error::Limit("FB2 missing images"));
                        }
                        xml.config_mut().check_end_names = false;
                        continue;
                    }
                    if name == b"binary" && !empty {
                        // Do not let the XML reader collect a multi-megabyte base64 token.
                        xml.get_mut().set_limit(MAX_FILE as u64);
                        let mut stream = xml.stream();
                        loop {
                            let bytes = stream.fill_buf()?;
                            if bytes.is_empty() {
                                return Err(invalid("truncated binary"));
                            }
                            let n = bytes.iter().position(|&b| b == b'<').unwrap_or(bytes.len());
                            if n == 0 {
                                break;
                            }
                            stream.consume(n);
                        }
                        if let Some(id) = attr(tag, b"id", out.enc)? {
                            id_bytes += id.len();
                            if out.images.len() >= 2048 || id_bytes > 512 * 1024 {
                                return Err(Error::Limit("FB2 images"));
                            }
                            out.images.insert(id, after..xml.buffer_position() + bom);
                        }
                    } else if name == b"title-info" && !empty {
                        info = true;
                    } else if info {
                        if name == b"author" && !empty {
                            in_author = true;
                            author.clear();
                        } else if name == b"genre" {
                            genre.clear();
                        } else if name == b"sequence"
                            && let Some(series) = attr(tag, b"name", out.enc)?
                        {
                            let number = attr(tag, b"number", out.enc)?;
                            out.tags.add_series(compact(&series), number.as_deref());
                        } else if name == b"image" && parent_name(&stack) == b"coverpage" {
                            out.cover = attr(tag, b"href", out.enc)?
                                .and_then(|v| v.strip_prefix('#').map(str::to_owned));
                        }
                    } else if name == b"body" && !empty {
                        body = true;
                        out.start = after;
                        if attr(tag, b"name", out.enc)?.is_some_and(|n| {
                            matches!(
                                n.trim().to_lowercase().as_str(),
                                "notes"
                                    | "comments"
                                    | "footnotes"
                                    | "endnotes"
                                    | "примечания"
                                    | "сноски"
                                    | "комментарии"
                            )
                        }) {
                            out.first_note.get_or_insert(out.parts.len());
                        }
                    } else if body {
                        if name == b"section" && !empty {
                            out.finish(before)?;
                            depth += 1;
                        } else if !in_title && before - out.start >= PART_BYTES && is_block(name) {
                            out.finish(before)?;
                        }
                        if name == b"title" && !empty {
                            in_title = true;
                            heading.clear();
                        }
                        if name == b"image" {
                            out.visible = true
                        }
                        if let Some(id) = attr(tag, b"id", out.enc)? {
                            id_bytes += id.len();
                            if out.ids.len() >= 16384 || id_bytes > 512 * 1024 {
                                return Err(Error::Limit("FB2 anchors"));
                            }
                            out.ids.entry(id).or_insert(out.parts.len());
                        }
                    }
                    if !empty {
                        // The vast majority of tags in a novel are plain paragraphs.
                        stack.push(match tag.name().as_ref() {
                            b"p" => Cow::Borrowed(b"p"),
                            other => Cow::Owned(other.to_vec()),
                        })
                    }
                }
                Event::End(tag) => {
                    if stack.last().map(AsRef::as_ref) != Some(tag.name().as_ref()) {
                        return Err(invalid("mismatched closing tag"));
                    }
                    let local = tag.local_name();
                    match local.as_ref() {
                        b"title-info" => info = false,
                        b"genre" if info => {
                            for label in genre.split([',', ';']) {
                                out.tags.add_genre(label);
                            }
                        }
                        b"author" if in_author => {
                            in_author = false;
                            out.tags.add_author(compact(&author));
                        }
                        b"first-name" | b"middle-name" | b"last-name" | b"nickname"
                            if in_author =>
                        {
                            append(&mut author, " ")
                        }
                        b"body" => {
                            out.finish(before)?;
                            body = false;
                        }
                        b"section" if body => depth = depth.saturating_sub(1),
                        b"p" if in_title => append(&mut heading, " "),
                        b"title" if body => {
                            in_title = false;
                            let title = compact(&heading);
                            if !title.is_empty() && out.first_note.is_none() {
                                title_bytes += title.len();
                                if out.contents.len() >= MAX_PARTS || title_bytes > 512 * 1024 {
                                    return Err(Error::Limit("FB2 contents"));
                                }
                                out.contents.push(ContentsEntry {
                                    title,
                                    depth: depth.saturating_sub(1),
                                    href: href(out.parts.len()),
                                    base: String::new(),
                                });
                            }
                        }
                        _ => {}
                    }
                    stack.pop();
                }
                Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) if info || body => {
                    let parent = parent_name(&stack);
                    if info {
                        match parent {
                            b"book-title" => append(&mut out.title, &text(&event, out.enc)?),
                            b"genre" => append(&mut genre, &text(&event, out.enc)?),
                            b"lang" => append(&mut out.lang, &text(&event, out.enc)?),
                            b"author" | b"first-name" | b"middle-name" | b"last-name"
                            | b"nickname"
                                if in_author =>
                            {
                                append(&mut author, &text(&event, out.enc)?)
                            }
                            _ => {}
                        }
                    } else {
                        let s = text(&event, out.enc)?;
                        if !s.trim().is_empty() {
                            out.visible = true;
                            append(&mut out.sample, &s);
                        }
                        if in_title {
                            append(&mut heading, &s)
                        }
                    }
                }
                _ => {}
            }
            // A quick opening may only publish ranges closed by the normal
            // parser. The in-progress paragraph and its heading stay private.
            if let Some(wanted) = early
                && out.parts.len() > wanted
                && (after >= 128 * 1024 || out.first_note.is_some())
            {
                out.contents.retain(|c| c.href != href(out.parts.len()));
                return Ok(out);
            }
            // Only a catalog hint. Opening the actual book always parses and
            // checks the entire stream, including the part after this prefix.
            if prefix
                && body
                && out.visible
                && out.first_note.is_none()
                && (out.has_language() || out.sample.len() >= MAX_LABEL - 3)
            {
                return Ok(out);
            }
        }
        if !root || !stack.is_empty() {
            return Err(invalid("incomplete XML"));
        }
        Ok(out)
    }
}

fn parent_name<'a>(stack: &'a [Cow<'static, [u8]>]) -> &'a [u8] {
    stack
        .last()
        .map(|n| quick_xml::name::QName(n).local_name().into_inner())
        .unwrap_or_default()
}

fn image_marker(name: &[u8]) -> bool {
    name.starts_with(b"||img_placeholder_") && name.ends_with(b"||")
}

fn is_block(name: &[u8]) -> bool {
    matches!(
        name,
        b"p" | b"v" | b"subtitle" | b"td" | b"th" | b"text-author" | b"date" | b"title"
    )
}

// Indexing validated the document as a whole. A byte range can start or end
// inside a section, but never inside an inline run.
fn render(
    xml: &str,
    chapter: &mut Chapter,
    ids: &BTreeMap<String, usize>,
    first_note: usize,
) -> Result<()> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().allow_unmatched_ends = true;
    reader.config_mut().check_end_names = false;
    let mut style = TextStyle::default();
    let mut lang = None;
    let mut stack = vec![];
    let mut in_block = false;
    let mut paragraph = Paragraph::default();
    let mut space = None;
    let mut link = None;
    let index = chapter.index;
    let mut spans = 0;
    loop {
        let event = reader.read_event().map_err(invalid)?;
        match &event {
            Event::Eof => break,
            Event::Start(tag) | Event::Empty(tag) => {
                let local = tag.local_name();
                let name = local.as_ref();
                let empty = matches!(event, Event::Empty(_));
                if image_marker(name) {
                    chapter.warnings.push("FB2: missing inline image".into());
                    continue;
                }
                if is_block(name) || name == b"image" || name == b"empty-line" {
                    space = None;
                    flush(&mut paragraph, &mut chapter.blocks);
                }
                let here = Locator {
                    chapter: index,
                    block: chapter.blocks.len(),
                    byte: paragraph.text.len(),
                };
                if let Some(id) = attr(tag, b"id", UTF_8)? {
                    chapter.anchors.entry(id).or_insert(here);
                }
                if name == b"image"
                    && let Some(src) = attr(tag, b"href", UTF_8)?
                    && let Some(id) = src.strip_prefix('#')
                {
                    chapter.blocks.push(Block::Image(ImageBlock {
                        source: id.to_owned(),
                        alt: attr(tag, b"alt", UTF_8)?.unwrap_or_default(),
                        intrinsic: None,
                        width: None,
                        height: None,
                        max_width: None,
                        max_height: None,
                        min_width: None,
                        min_height: None,
                        width_hint: None,
                        height_hint: None,
                    }));
                }
                if empty {
                    continue;
                }
                stack.push((style, lang.clone(), in_block));
                if let Some(language) = attr(tag, b"lang", UTF_8)? {
                    if language.len() > 63 {
                        return Err(Error::Limit("FB2 language tag"));
                    }
                    lang = Some(language);
                }
                if is_block(name) {
                    in_block = true
                }
                match name {
                    b"title" | b"subtitle" => {
                        style.bold = true;
                        style.align = TextAlign::Center;
                        style.scale = if name == b"title" { 1.25 } else { 1.1 };
                    }
                    b"strong" | b"th" => style.bold = true,
                    b"em" | b"emphasis" | b"cite" | b"epigraph" => style.italic = true,
                    b"text-author" => style.align = TextAlign::Right,
                    b"sup" | b"sub" => style.scale = 0.8,
                    b"p" if style.align == TextAlign::Start => {
                        style.indent = TextIndent::Em(1.);
                        style.align = TextAlign::Justify;
                    }
                    b"a" => {
                        if let Some(reference) = attr(tag, b"href", UTF_8)?
                            && let Some(id) = reference.strip_prefix('#')
                            && let Some(dest) = ids.get(id)
                        {
                            let noteref = *dest >= first_note
                                || attr(tag, b"type", UTF_8)?
                                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("note"));
                            link = Some((here, format!("{}#{id}", href(*dest)), noteref));
                        }
                    }
                    _ => {}
                }
            }
            Event::End(tag) => {
                let local = tag.local_name();
                let name = local.as_ref();
                if name == b"a"
                    && let Some((start, href, noteref)) = link.take()
                    && start.block == chapter.blocks.len()
                    && start.byte < paragraph.text.len()
                {
                    // Whitespace preceding the opening tag can be deferred
                    // until the first visible run. Keep it outside the marker.
                    let label = paragraph.text[start.byte..].trim_start();
                    if !label.is_empty() {
                        chapter.links.push(DocumentLink {
                            start: Locator {
                                byte: paragraph.text.len() - label.len(),
                                ..start
                            },
                            end: Locator {
                                byte: paragraph.text.len(),
                                ..start
                            },
                            noteref: noteref || super::notes::legacy_reference(&href, label),
                            href,
                            label: label.to_owned(),
                        });
                    }
                }
                if is_block(name) {
                    space = None;
                    flush(&mut paragraph, &mut chapter.blocks);
                }
                (style, lang, in_block) = stack.pop().unwrap_or_default();
            }
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) if in_block => {
                let s = text(&event, UTF_8)?;
                let before = paragraph.spans.len();
                // XML formatting spaces collapse across inline elements.
                // Delay the space to keep trailing indentation out of blocks.
                // Only XML whitespace collapses, in particular NBSP survives.
                for run in s.split_inclusive([' ', '\t', '\r', '\n']) {
                    let word = run.trim_end_matches([' ', '\t', '\r', '\n']);
                    if !word.is_empty() {
                        if let Some((style, lang)) = space.take() {
                            paragraph.push(" ", style, lang);
                        }
                        paragraph.push(word, style, lang.clone());
                    }
                    if run.len() != word.len() && !paragraph.text.is_empty() && space.is_none() {
                        space = Some((style, lang.clone()));
                    }
                }
                spans += paragraph.spans.len() - before;
            }
            _ => {}
        }
        if spans > super::MAX_CHAPTER_SPANS || chapter.blocks.len() > super::MAX_CHAPTER_ITEMS {
            return Err(Error::Limit("FB2 chapter items"));
        }
    }
    flush(&mut paragraph, &mut chapter.blocks);
    Ok(())
}

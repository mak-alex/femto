//! OPUB as written by the Picco converter (BFPE, version 3). Its directories
//! contain absolute (offset, length) pairs. Each chapter has its own paragraph
//! and run tables, so reading one chapter needs no scan of the book's text.
use super::{
    Block, BookTags, Chapter, ContentsEntry, Document, DocumentLink, Error, ImageBlock, Locator,
    Metadata, Paragraph, Result, Source, TextAlign, TextStyle, flush, image,
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    ops::Range,
    path::Path,
};

const MAX_FILE: usize = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_TABLE: usize = 256 * 1024;
const WINDOW: usize = 128 * 1024;
const HEADER: usize = 104;

fn invalid() -> Error {
    Error::Document("invalid or unsupported OPUB (expected BFPE v3)".into())
}

// All offsets on disk are little-endian. Bound even relative offsets before
// addition on a 32-bit reader, and restrict each string to its own record.
fn word(data: &[u8], i: usize) -> Result<usize> {
    let n =
        u32::from_le_bytes(data.get(i..i + 4).ok_or_else(invalid)?.try_into().unwrap()) as usize;
    if n > MAX_FILE {
        return Err(invalid());
    }
    Ok(n)
}

fn short(data: &[u8], i: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(data.get(i..i + 2).ok_or_else(invalid)?.try_into().unwrap()) as usize)
}

fn at(data: &[u8], i: usize) -> Result<&[u8]> {
    let target = i + word(data, i)?;
    data.get(target..).ok_or_else(invalid)
}

fn string(data: &[u8], i: usize) -> Result<&str> {
    let s = at(data, i)?;
    let bytes = s.get(4..4 + word(s, 0)?).ok_or_else(invalid)?;
    str::from_utf8(bytes).map_err(|_| invalid())
}

fn range(data: &[u8], pos: usize, limit: usize) -> Result<Range<usize>> {
    let start = word(data, pos)?;
    let end = start + word(data, pos + 4)?;
    if end > limit {
        return Err(invalid());
    }
    Ok(start..end)
}

fn read(file: &mut File, r: Range<usize>, cap: usize) -> Result<Vec<u8>> {
    if r.is_empty() || r.len() > cap || r.start < HEADER {
        return Err(invalid());
    }
    let mut bytes = vec![0; r.len()];
    file.seek(SeekFrom::Start(r.start as u64))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

struct Header {
    metadata: Range<usize>,
    contents: Range<usize>,
    chapters: Range<usize>,
    images: Range<usize>,
    size: usize,
}

impl Header {
    fn open(file: &mut File) -> Result<Self> {
        let size = file.metadata()?.len();
        if size > MAX_FILE as u64 {
            return Err(Error::Limit("OPUB file size"));
        }
        let size = size as usize;
        let mut data = [0; HEADER];
        file.rewind()?;
        file.read_exact(&mut data)?;
        if word(&data, 0)? != 36
            || word(&data, 36)? != 28
            || &data[40..48] != b"\0\x01\0\x03BFPE"
            || word(&data, 96)? != size
            || word(&data, 100)? != 0
        {
            return Err(invalid());
        }
        let directory = |i| -> Result<Range<usize>> {
            let r = range(&data, i, size)?;
            if r.len() > 8 * MAX_ENTRIES || r.len() % 8 != 0 {
                return Err(invalid());
            }
            Ok(r)
        };
        let chapters = directory(64)?;
        if chapters.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            metadata: range(&data, 48, size)?,
            contents: directory(56)?,
            chapters,
            images: directory(80)?,
            size,
        })
    }

    fn metadata(
        &self,
        file: &mut File,
        path: &Path,
        id: String,
    ) -> Result<(Metadata, Option<usize>)> {
        let bytes = read(file, self.metadata.clone(), 16 * 1024)?;
        let fields = at(at(&bytes, 0)?, 4)?;
        let count = word(fields, 0)?;
        if count > 128 {
            return Err(invalid());
        }
        let (mut title, mut creator, mut language, mut cover) = ("", "", "und", None);
        for i in 0..count {
            let pair = at(fields, 4 + i * 4)?;
            let value = string(pair, 8)?.trim();
            match string(pair, 4)? {
                "title" => title = value,
                "creator" => creator = value,
                "language" => language = value,
                "cover-origin" => cover = value.parse().ok(),
                _ => {}
            }
        }
        let mut tags = BookTags::default();
        if creator != "Без автора" {
            for author in creator.split(',') {
                tags.add_author(author.trim().to_owned());
            }
        }
        // Some conversions store the entire filename in the title field.
        // Only interpret a strictly numbered author/title/year pattern.
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && let Some((_, name)) = super::numbered_filename(stem)
        {
            if title == stem || path.file_name().is_some_and(|f| f == title) {
                title = name;
            }
            if let Some((series, number)) = super::numbered_folder(path, stem) {
                tags.add_series(series.to_owned(), Some(number));
            }
        }
        Ok((
            Metadata {
                id,
                title: title.chars().take(256).collect(),
                author: tags.byline(),
                tags,
                language: language.chars().take(63).collect(),
                chapters: vec![],
                contents: vec![],
            }
            .with_filename_fallback(path),
            cover,
        ))
    }

    fn directory(&self, file: &mut File, r: Range<usize>) -> Result<Vec<Range<usize>>> {
        if r.is_empty() {
            return Ok(vec![]);
        }
        let bytes = read(file, r, 8 * MAX_ENTRIES)?;
        bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|record| range(record, 0, self.size))
            .collect()
    }
}

/// Extra evidence for author grouping, available from a cached path alone.
pub(crate) fn numbered_byline(path: &Path) -> Option<(&str, &str)> {
    if !path.extension()?.eq_ignore_ascii_case("opub") {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    let (series, _) = super::numbered_folder(path, stem)?;
    let (byline, _) = super::numbered_filename(stem)?;
    Some((series, byline))
}

pub(super) fn preview(
    file: &mut File,
    path: &Path,
    id: &str,
) -> Result<crate::state::LibraryMetadata> {
    let header = Header::open(file)?;
    let (meta, _) = header.metadata(file, path, id.to_owned())?;
    Ok(crate::state::LibraryMetadata::from_document(&meta))
}

struct Part {
    chapter: usize,
    first: usize,
    limit: usize,
    weight: usize,
}

// The descriptor follows the text and the two index tables. A paragraph
// points to consecutive runs. A run points to one text, image, break or link.
struct Tables {
    start: usize,
    text_len: usize,
    bytes: Vec<u8>,
    runs: usize,
    count: usize,
    items: usize,
}

impl Tables {
    fn load(file: &mut File, entry: Range<usize>, start: usize) -> Result<Self> {
        let bytes = read(file, entry.clone(), 128)?;
        let desc = at(&bytes, 0)?;
        if word(desc, 8)? != start || word(desc, 12)? != entry.start - start {
            return Err(invalid());
        }
        let size = entry.start - start;
        let paras = range(desc, 16, size)?;
        let runs = range(desc, 40, size)?;
        let count = word(desc, 48)?;
        let items = word(desc, 52)?;
        if count == 0
            || count > super::MAX_CHAPTER_ITEMS
            || items > super::MAX_CHAPTER_SPANS
            || paras.len() != count * 20
            || runs.len() != items * 8
            || runs.start < paras.end
            || runs.end != size
        {
            return Err(invalid());
        }
        let bytes = read(file, start + paras.start..entry.start, MAX_TABLE)?;
        Ok(Self {
            start,
            text_len: paras.start,
            bytes,
            runs: runs.start - paras.start,
            count,
            items,
        })
    }
    fn run(&self, n: usize) -> Result<Range<usize>> {
        if n >= self.items {
            return Err(invalid());
        }
        range(&self.bytes, self.runs + 8 * n, self.text_len)
    }
    fn paragraph(&self, n: usize) -> Result<Range<usize>> {
        if n >= self.count || word(&self.bytes, 20 * n)? != 1 {
            return Err(invalid());
        }
        let r = range(&self.bytes, 20 * n + 12, self.items)?;
        if r.is_empty() {
            return Err(invalid());
        }
        Ok(r)
    }
    fn split(&self, chapter: usize, parts: &mut Vec<Part>) -> Result<()> {
        let mut first = 0;
        let mut offset = 0;
        for i in 1..self.count {
            let next = self.run(self.paragraph(i)?.start)?.start;
            if next >= offset + WINDOW {
                if parts.len() >= MAX_ENTRIES {
                    return Err(Error::Limit("OPUB sections"));
                }
                parts.push(Part {
                    chapter,
                    first,
                    limit: i,
                    weight: next - offset,
                });
                first = i;
                offset = next;
            }
        }
        parts.push(Part {
            chapter,
            first,
            limit: self.count,
            weight: self.text_len - offset,
        });
        Ok(())
    }
}

pub(super) struct Book {
    file: File,
    chapters: Vec<Range<usize>>,
    parts: Vec<Part>,
    images: Vec<Range<usize>>,
    cover: Option<usize>,
}

fn start(chapters: &[Range<usize>], i: usize) -> usize {
    if i == 0 {
        256
    } else {
        chapters[i - 1].end.next_multiple_of(8)
    }
}

impl Book {
    pub(super) fn open(path: &Path, mut file: File, id: String) -> Result<Document> {
        let header = Header::open(&mut file)?;
        let (mut metadata, cover) = header.metadata(&mut file, path, id)?;
        let chapters = header.directory(&mut file, header.chapters.clone())?;
        let images = header.directory(&mut file, header.images.clone())?;
        let mut parts = Vec::new();
        for (chapter, entry) in chapters.iter().enumerate() {
            let offset = start(&chapters, chapter);
            if entry.start <= offset || !(84..=128).contains(&entry.len()) {
                return Err(invalid());
            }
            let weight = entry.start - offset;
            // The directory alone is enough for normal sections. Split oversized
            // ones at paragraph boundaries without reading the text at open.
            if weight > WINDOW * 3 / 2 {
                Tables::load(&mut file, entry.clone(), offset)?.split(chapter, &mut parts)?;
            } else {
                parts.push(Part {
                    chapter,
                    first: 0,
                    limit: usize::MAX,
                    weight,
                });
            }
            if parts.len() > MAX_ENTRIES {
                return Err(Error::Limit("OPUB sections"));
            }
        }
        metadata.chapters = (0..parts.len()).map(|n| format!("opub-{n}")).collect();
        let weights = parts.iter().map(|p| p.weight as u64).collect();
        let mut book = Self {
            file,
            chapters,
            parts,
            images,
            cover,
        };
        book.contents(&header, &mut metadata)?;
        Ok(Document {
            metadata,
            source: Source::Opub(Box::new(book)),
            path: Some(path.to_owned()),
            supplemental: vec![],
            progress_weights: Some(weights),
        })
    }

    fn href(&self, chapter: usize, block: usize) -> Result<String> {
        if chapter >= self.chapters.len() {
            return Err(invalid());
        }
        let n = self
            .parts
            .partition_point(|part| (part.chapter, part.first) <= (chapter, block))
            - 1;
        Ok(format!("opub-{n}#b{block}"))
    }

    fn contents(&mut self, header: &Header, metadata: &mut Metadata) -> Result<()> {
        let entries = header.directory(&mut self.file, header.contents.clone())?;
        let Some(first) = entries.first() else {
            return Ok(());
        };
        let base = first.start;
        let data = read(
            &mut self.file,
            base..header.contents.start,
            super::MAX_NAVIGATION_BYTES,
        )?;
        let mut last = base;
        for entry in entries {
            if entry.start < last || entry.end > header.contents.start {
                return Err(invalid());
            }
            last = entry.end;
            let bytes = &data[entry.start - base..entry.end - base];
            let root = word(bytes, 0)?;
            let (key, depth, chapter, block) = match root {
                12 => continue, // document title, pointing to toc.ncx
                16 => (8, short(bytes, root + 4)?, short(bytes, root + 6)?, 0),
                20 => (
                    12,
                    short(bytes, root + 6)?,
                    short(bytes, root + 8)?,
                    short(bytes, root + 10)?,
                ),
                _ => return Err(invalid()),
            };
            let title = string(bytes, root + key)?;
            metadata.contents.push(ContentsEntry {
                title: title.chars().take(256).collect(),
                href: self.href(chapter, block)?,
                depth: depth.saturating_sub(1).min(32),
                base: String::new(),
            });
        }
        Ok(())
    }

    pub(super) fn chapter(&mut self, chapter: &mut Chapter) -> Result<()> {
        let part = self.parts.get(chapter.index).ok_or_else(invalid)?;
        let idx = Tables::load(
            &mut self.file,
            self.chapters[part.chapter].clone(),
            start(&self.chapters, part.chapter),
        )?;
        let end = part.limit.min(idx.count);
        let first = idx.paragraph(part.first)?.start;
        let limit = idx.paragraph(end - 1)?.end;
        let base = idx.run(first)?.start;
        let last = idx.run(limit - 1)?.end;
        let data = read(
            &mut self.file,
            idx.start + base..idx.start + last,
            MAX_TABLE,
        )?;
        let mut previous = first;
        let mut pos = base;
        let mut images = 0;
        for n in part.first..end {
            let range = idx.paragraph(n)?;
            if range.start != previous {
                return Err(invalid());
            }
            previous = range.end;
            let style = word(&idx.bytes, 20 * n + 4)?;
            let mut p = Paragraph::default();
            chapter.anchors.insert(
                format!("b{n}"),
                Locator {
                    chapter: chapter.index,
                    block: chapter.blocks.len(),
                    byte: 0,
                },
            );
            for i in range {
                let run = idx.run(i)?;
                if run.start < pos || run.end > last || run.is_empty() || run.len() > 4096 {
                    return Err(invalid());
                }
                pos = run.end;
                let record = at(&data[run.start - base..run.end - base], 0)?;
                let body = at(record, 8)?;
                match record[7] {
                    1 => push(&mut p, body, style)?,
                    2 => {
                        images += 1;
                        if images > 256 {
                            return Err(Error::Limit("OPUB images"));
                        }
                        flush(&mut p, &mut chapter.blocks);
                        chapter.blocks.push(Block::Image(ImageBlock {
                            source: format!("opub-image-{}", word(body, 4)?),
                            alt: String::new(),
                            width: None,
                            height: None,
                            min_width: None,
                            min_height: None,
                            max_width: None,
                            max_height: None,
                            intrinsic: None,
                            width_hint: None,
                            height_hint: None,
                        }));
                    }
                    3 => p.push("\n", TextStyle::default(), None),
                    4 => {
                        let dest = short(body, 6)?;
                        let block = short(body, 8)?;
                        let start = Locator {
                            chapter: chapter.index,
                            block: chapter.blocks.len(),
                            byte: p.text.len(),
                        };
                        push(&mut p, at(body, 16)?, style)?;
                        let end = Locator {
                            byte: p.text.len(),
                            ..start
                        };
                        let reference = string(body, 20)?;
                        let label = &p.text[start.byte..];
                        chapter.links.push(DocumentLink {
                            start,
                            end,
                            label: label.to_owned(),
                            href: self.href(dest, block)?,
                            noteref: reference.starts_with("#n_")
                                || super::notes::legacy_reference(reference, label),
                        });
                    }
                    _ => return Err(invalid()),
                }
            }
            flush(&mut p, &mut chapter.blocks);
        }
        Ok(())
    }

    pub(super) fn cover(&mut self) -> Option<Vec<u8>> {
        self.image(self.cover?).ok()
    }

    pub(super) fn gray_cover(&mut self) -> Option<image::GrayImage> {
        self.gray_image(self.cover?).ok()
    }

    pub(super) fn resource(&mut self, href: &str) -> Result<Vec<u8>> {
        let n = href
            .strip_prefix("opub-image-")
            .and_then(|s| s.parse().ok())
            .ok_or_else(invalid)?;
        self.image(n)
    }

    fn gray_image(&mut self, n: usize) -> Result<image::GrayImage> {
        let r = self.images.get(n).ok_or_else(invalid)?;
        if r.is_empty() || r.len() > image::MAX_IMAGE_PIXELS + 128 || r.start < HEADER {
            return Err(invalid());
        }
        // BFPE raster headers and padding fit in 128 bytes. Read the
        // directory first, then the pixels directly into their final buffer.
        let mut header = [0; 128];
        let raw = &mut header[..r.len().min(128)];
        self.file.seek(SeekFrom::Start(r.start as u64))?;
        self.file.read_exact(raw)?;
        let record = at(raw, 0)?;
        let pixels = at(at(record, 12)?, 4)?;
        let width = word(record, 16)?;
        let height = word(record, 20)?;
        let len = word(pixels, 0)?;
        if record[9] != 1
            || width == 0
            || height == 0
            || width > image::MAX_DIMENSION as usize
            || height > image::MAX_DIMENSION as usize
            || width * height != len
            || len > image::MAX_IMAGE_PIXELS
        {
            return Err(invalid());
        }
        let offset = raw.len() - pixels.len() + 4;
        if offset + len > r.len() {
            return Err(invalid());
        }
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(len)
            .map_err(|_| Error::Limit("OPUB image memory"))?;
        pixels.resize(len, 0);
        self.file.seek(SeekFrom::Start((r.start + offset) as u64))?;
        self.file.read_exact(&mut pixels)?;
        Ok(image::GrayImage {
            size: image::Size {
                width: width as u32,
                height: height as u32,
            },
            pixels,
        })
    }

    fn image(&mut self, n: usize) -> Result<Vec<u8>> {
        let image = self.gray_image(n)?;
        // The renderer consumes encoded images. Wrap the 8-bit grayscale
        // raster as a stored PNG, without spending CPU on recompression.
        let mut output = Vec::new();
        let mut encoder = png::Encoder::new(&mut output, image.size.width, image.size.height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_compression(png::Compression::NoCompression);
        encoder.write_header()?.write_image_data(&image.pixels)?;
        Ok(output)
    }
}

fn push(p: &mut Paragraph, body: &[u8], para_style: usize) -> Result<()> {
    let kind = word(body, 8)?;
    let heading = para_style == 5 || kind == 6;
    p.push(
        string(body, 4)?,
        TextStyle {
            bold: heading,
            italic: kind == 17 || kind == 14,
            scale: if heading { 1.12 } else { 1.0 },
            align: if heading {
                TextAlign::Center
            } else {
                TextAlign::Start
            },
            ..Default::default()
        },
        None,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn thumbnail_reads_only_grayscale_pixels_inside_the_declared_record() {
        let mut file = tempfile::tempfile().unwrap();
        let mut data = [0; 72];
        for (position, value) in [
            (0, 28_u32),
            (40, 20),
            (44, 10),
            (48, 20),
            (64, 4),
            (68, 200),
        ] {
            data[position..position + 4].copy_from_slice(&value.to_le_bytes());
        }
        data[37] = 1;
        file.write_all(&[0; HEADER]).unwrap();
        file.write_all(&data).unwrap();
        let pixels: Vec<u8> = (0..200).collect();
        file.write_all(&pixels).unwrap();
        let mut book = Book {
            file,
            chapters: vec![],
            parts: vec![],
            images: std::iter::once(HEADER..HEADER + data.len() + pixels.len()).collect(),
            cover: Some(0),
        };
        let cover = book.gray_cover().unwrap();
        assert_eq!((cover.size.width, cover.size.height), (10, 20));
        assert_eq!(cover.pixels, pixels);
        // The last byte is physically present but belongs to another record.
        book.images[0].end -= 1;
        assert!(book.gray_cover().is_none());
    }
}

//! Streaming subset of UTF-8 or Windows-1251 FictionBook. The main body is flattened into the
//! same byte-addressed interface as TXT. Neither embedded images nor a second
//! notes body are copied to the card. No DTDs or external entity resolution.
use super::{native::Native, word};

const RECENT: usize = 32;
const STEP: u32 = 1024;

#[derive(Clone, Copy)]
struct Mark {
    raw: u32,
    text: u32,
}

pub struct Index {
    marks: [Mark; 128],
    recent: [Mark; RECENT],
    count: usize,
    stride: u32,
    tail: Mark,
    cp1251: bool,
    pub done: bool,
}

impl Index {
    pub const fn new() -> Self {
        Self {
            marks: [Mark { raw: 0, text: 0 }; 128],
            recent: [Mark { raw: 0, text: 0 }; RECENT],
            count: 0,
            stride: 4096,
            tail: Mark { raw: 0, text: 0 },
            cp1251: false,
            done: false,
        }
    }

    pub fn begin(&mut self, file: &mut Native, block: &mut [u8]) -> Option<()> {
        let n = file.read(0, block)?;
        let declaration = &block[..n.min(256)];
        let declaration = &declaration[..declaration
            .iter()
            .position(|&b| b == b'>')
            .unwrap_or(declaration.len())];
        self.cp1251 = [b"windows-1251".as_slice(), b"cp1251"].iter().any(|name| {
            declaration
                .windows(name.len())
                .any(|v| v.eq_ignore_ascii_case(name))
        });
        let mut input = Input::at(file, block, 0, self.cp1251);
        loop {
            if input.byte()? == b'<' && matches!(input.tag()?, Tag::Body) {
                break;
            }
        }
        self.tail = Mark {
            raw: input.raw,
            text: 0,
        };
        self.marks[0] = self.tail;
        self.recent.fill(self.tail);
        self.count = 1;
        self.stride = 4096;
        self.done = false;
        Some(())
    }
    // Keep dense seek points around the current page even after the distant
    // index has thinned out. A boundary can be up to six bytes past a step.
    fn remember(&mut self, raw: u32, text: u32, len: usize) {
        if text % STEP < len as u32 {
            self.recent[(text / STEP) as usize % RECENT] = Mark { raw, text };
        }
    }

    fn seek_point(&self, offset: u32) -> Mark {
        let i = self.marks[..self.count].partition_point(|mark| mark.text <= offset);
        let mut best = self.marks[i - 1];
        for mark in self.recent {
            if mark.text <= offset && mark.text > best.text {
                best = mark;
            }
        }
        best
    }

    // The optional progress extension is only a hint. Resume a few pages
    // before the saved screen so a reverse turn has a nearby starting point.
    pub fn checkpoint(&self, position: u32, out: &mut [u8]) {
        let mark = self.seek_point(position.saturating_sub(8192));
        out[..4].copy_from_slice(&mark.raw.to_le_bytes());
        out[4..8].copy_from_slice(&mark.text.to_le_bytes());
    }

    pub fn resume(&mut self, position: u32, raw_limit: u32, data: &[u8]) {
        let raw = word(data);
        let text = word(&data[4..]);
        if raw > self.marks[0].raw
            && raw < raw_limit
            && text > 0
            && text <= position
            && u64::from(text) <= 2 * u64::from(raw)
        {
            self.tail = Mark { raw, text };
            self.marks[1] = self.tail;
            self.count = 2;
        }
    }

    pub fn estimate(&self, raw_size: u32) -> u32 {
        if self.done {
            return self.tail.text;
        }
        let remaining = raw_size.saturating_sub(self.tail.raw) as u64;
        let part = self.tail.text as u64;
        let raw = self.tail.raw.saturating_sub(self.marks[0].raw).max(1) as u64;
        (part + remaining.saturating_mul(part) / raw).min(u32::MAX as u64) as u32
    }
    pub fn extend(&mut self, file: &mut Native, block: &mut [u8], target: u32) -> Option<u32> {
        if self.done || self.tail.text >= target {
            return Some(self.tail.text);
        }
        let target = target.max(self.tail.text.saturating_add(8192));
        let mut input = Input::at(file, block, self.tail.raw, self.cp1251);
        let mut text = self.tail.text;
        while text < target {
            let chunk = input.next(text == 0)?;
            if chunk.len == 0 {
                self.done = true;
                break;
            }
            text = text.checked_add(chunk.len as u32)?;
            self.remember(input.raw, text, chunk.len);
            if text - self.marks[self.count - 1].text < self.stride {
                continue;
            }
            // Thin the index for long books instead of growing RAM usage.
            // Every mark is between complete characters, outside tags.
            if self.count == self.marks.len() {
                self.count /= 2;
                for i in 1..self.count {
                    self.marks[i] = self.marks[2 * i];
                }
                self.stride *= 2;
            }
            self.marks[self.count] = Mark {
                raw: input.raw,
                text,
            };
            self.count += 1;
        }
        self.tail = Mark {
            raw: input.raw,
            text,
        };
        Some(text)
    }

    pub fn read(
        &mut self,
        file: &mut Native,
        block: &mut [u8],
        offset: u32,
        out: &mut [u8],
    ) -> usize {
        let Mark { raw, mut text } = self.seek_point(offset);
        let mut input = Input::at(file, block, raw, self.cp1251);
        let mut written = 0;
        while written < out.len() {
            let Some(chunk) = input.next(text == 0) else {
                break;
            };
            if chunk.len == 0 {
                break;
            }
            let skip = offset.saturating_sub(text) as usize;
            if skip < chunk.len {
                let n = (chunk.len - skip).min(out.len() - written);
                out[written..written + n].copy_from_slice(&chunk.bytes[skip..skip + n]);
                written += n;
            }
            text += chunk.len as u32;
            self.remember(input.raw, text, chunk.len);
        }
        written
    }
}

struct Input<'a> {
    file: &'a mut Native,
    block: &'a mut [u8],
    cp1251: bool,
    cursor: usize,
    end: usize,
    raw: u32,
}

// One scalar with up to two preceding line breaks.
#[derive(Default)]
struct Chunk {
    bytes: [u8; 6],
    len: usize,
}

enum Tag {
    Body,
    End,
    Paragraph,
    Gap,
    Inline,
}

impl<'a> Input<'a> {
    fn at(file: &'a mut Native, block: &'a mut [u8], raw: u32, cp1251: bool) -> Self {
        Self {
            cp1251,
            file,
            block,
            raw,
            cursor: 0,
            end: 0,
        }
    }

    fn byte(&mut self) -> Option<u8> {
        if self.cursor == self.end {
            self.end = self.file.read(self.raw, self.block)?;
            self.cursor = 0;
            if self.end == 0 {
                return None;
            }
        }
        let b = self.block[self.cursor];
        self.cursor += 1;
        self.raw = self.raw.checked_add(1)?;
        Some(b)
    }

    fn tag(&mut self) -> Option<Tag> {
        let mut b = self.byte()?;
        if b == b'!' {
            if self.byte()? != b'-' || self.byte()? != b'-' {
                return None;
            }
            let mut hyphens = 0;
            loop {
                match self.byte()? {
                    b'>' if hyphens == 2 => return Some(Tag::Inline),
                    b'-' => hyphens = (hyphens + 1).min(2),
                    _ => hyphens = 0,
                }
            }
        }
        let closing = b == b'/';
        if closing {
            b = self.byte()?;
        }
        let mut name = [0u8; 16];
        let mut n = 0;
        while !b.is_ascii_whitespace() && !matches!(b, b'>' | b'/') {
            if b == b':' {
                n = 0;
            } else if n < name.len() {
                name[n] = b;
                n += 1;
            }
            b = self.byte()?;
        }
        let mut quote = 0;
        while b != b'>' || quote != 0 {
            if b == quote {
                quote = 0;
            } else if quote == 0 && matches!(b, b'\'' | b'"') {
                quote = b;
            }
            b = self.byte()?;
        }
        Some(match &name[..n] {
            b"body" if closing => Tag::End,
            b"body" => Tag::Body,
            b"empty-line" => Tag::Gap,
            b"p" | b"v" | b"title" | b"subtitle" | b"section" | b"br" | b"text-author"
            | b"stanza" | b"tr" | b"epigraph" | b"cite" => Tag::Paragraph,
            _ => Tag::Inline,
        })
    }

    fn entity(&mut self) -> Option<char> {
        let mut name = [0u8; 12];
        let mut n = 0;
        loop {
            let b = self.byte()?;
            if b == b';' {
                break;
            }
            *name.get_mut(n)? = b;
            n += 1;
        }
        match &name[..n] {
            b"amp" => Some('&'),
            b"apos" => Some('\''),
            b"lt" => Some('<'),
            b"gt" => Some('>'),
            b"quot" => Some('"'),
            b"nbsp" => Some('\u{a0}'),
            bytes => {
                let number = core::str::from_utf8(bytes).ok()?.strip_prefix('#')?;
                let code = match number.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)
            }
        }
    }

    fn scalar(&mut self, first: u8) -> Option<char> {
        if self.cp1251 && first >= 0x80 {
            const TABLE: [u16; 64] = [
                0x0402, 0x0403, 0x201a, 0x0453, 0x201e, 0x2026, 0x2020, 0x2021, 0x20ac, 0x2030,
                0x0409, 0x2039, 0x040a, 0x040c, 0x040b, 0x040f, 0x0452, 0x2018, 0x2019, 0x201c,
                0x201d, 0x2022, 0x2013, 0x2014, 0xfffd, 0x2122, 0x0459, 0x203a, 0x045a, 0x045c,
                0x045b, 0x045f, 0x00a0, 0x040e, 0x045e, 0x0408, 0x00a4, 0x0490, 0x00a6, 0x00a7,
                0x0401, 0x00a9, 0x0404, 0x00ab, 0x00ac, 0x00ad, 0x00ae, 0x0407, 0x00b0, 0x00b1,
                0x0406, 0x0456, 0x0491, 0x00b5, 0x00b6, 0x00b7, 0x0451, 0x2116, 0x0454, 0x00bb,
                0x0458, 0x0405, 0x0455, 0x0457,
            ];
            return match first {
                0x98 => None,
                0xc0.. => char::from_u32(0x410 + u32::from(first - 0xc0)),
                _ => char::from_u32(u32::from(TABLE[usize::from(first - 0x80)])),
            };
        }
        let n = match first {
            0..=127 => return Some(first as char),
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return None,
        };
        let mut bytes = [first; 4];
        for b in &mut bytes[1..n] {
            *b = self.byte()?;
        }
        core::str::from_utf8(&bytes[..n]).ok()?.chars().next()
    }

    // Defer separators until there is another scalar. At every returned
    // character the XML parser has no outstanding whitespace or entity state.
    fn next(&mut self, first: bool) -> Option<Chunk> {
        let mut breaks = 0;
        let mut space = false;
        loop {
            let ch = match self.byte()? {
                b'<' => {
                    match self.tag()? {
                        Tag::End => return Some(Chunk::default()),
                        Tag::Body => return None,
                        Tag::Gap => breaks = 2,
                        Tag::Paragraph => breaks = breaks.max(1),
                        Tag::Inline => (),
                    }
                    continue;
                }
                b'&' => self.entity()?,
                b => self.scalar(b)?,
            };
            if ch.is_ascii_whitespace() {
                space = true;
                continue;
            }
            if ch == '\0' {
                return None;
            }
            let mut chunk = Chunk::default();
            if !first && breaks > 0 {
                chunk.bytes[..breaks].fill(b'\n');
                chunk.len = breaks;
            } else if !first && space {
                chunk.bytes[0] = b' ';
                chunk.len = 1;
            }
            chunk.len += ch.encode_utf8(&mut chunk.bytes[chunk.len..]).len();
            return Some(chunk);
        }
    }
}

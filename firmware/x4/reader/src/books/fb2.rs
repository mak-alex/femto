//! Streaming subset of UTF-8 FictionBook. The main body is flattened into the
//! same byte-addressed interface as TXT. Neither embedded images nor a second
//! notes body are copied to the card. No DTDs or external entity resolution.
use super::File;

#[derive(Clone, Copy)]
struct Mark {
    raw: u32,
    text: u32,
}

pub struct Index {
    marks: [Mark; 128],
    count: usize,
}

impl Index {
    pub const fn new() -> Self {
        Self {
            marks: [Mark { raw: 0, text: 0 }; 128],
            count: 0,
        }
    }

    pub fn build(&mut self, file: &mut File, block: &mut [u8]) -> Option<u32> {
        let mut input = Input::at(file, block, 0)?;
        loop {
            if input.byte()? == b'<' && matches!(input.tag()?, Tag::Body) {
                break;
            }
        }
        self.marks[0] = Mark {
            raw: input.raw,
            text: 0,
        };
        self.count = 1;
        let mut stride = 4096;
        let mut text = 0u32;
        loop {
            let chunk = input.next(text == 0)?;
            if chunk.len == 0 {
                return Some(text);
            }
            text = text.checked_add(chunk.len as u32)?;
            if text - self.marks[self.count - 1].text < stride {
                continue;
            }
            // Thin the index for long books instead of growing RAM usage.
            // Every mark is between complete characters, outside tags.
            if self.count == self.marks.len() {
                self.count /= 2;
                for i in 1..self.count {
                    self.marks[i] = self.marks[2 * i];
                }
                stride *= 2;
            }
            self.marks[self.count] = Mark {
                raw: input.raw,
                text,
            };
            self.count += 1;
        }
    }

    pub fn read(&self, file: &mut File, block: &mut [u8], offset: u32, out: &mut [u8]) -> usize {
        let i = self.marks[..self.count].partition_point(|mark| mark.text <= offset);
        let Mark { raw, mut text } = self.marks[i - 1];
        let Some(mut input) = Input::at(file, block, raw) else {
            return 0;
        };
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
        }
        written
    }
}

struct Input<'a> {
    file: &'a mut File,
    block: &'a mut [u8],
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
    fn at(file: &'a mut File, block: &'a mut [u8], raw: u32) -> Option<Self> {
        if !file.seek(raw) {
            return None;
        }
        Some(Self {
            file,
            block,
            raw,
            cursor: 0,
            end: 0,
        })
    }

    fn byte(&mut self) -> Option<u8> {
        if self.cursor == self.end {
            self.end = self.file.read(self.block);
            self.cursor = 0;
            if self.end == 0 {
                return None;
            }
        }
        let b = self.block[self.cursor];
        self.cursor += 1;
        self.raw += 1;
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

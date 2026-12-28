//! Incremental XML tokenization for EPUB metadata and XHTML. We only keep
//! the opening tag. Comments, quoted attributes and CDATA can cross reads.
//! DTDs are skipped as a whole, with no declarations or external entities.
pub(super) enum Event<'a> {
    Markup(&'a [u8], bool),
    Byte(u8),
    Cdata(u8, u8),
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Text,
    Tag,
    Comment,
    Cdata,
}

pub(super) struct Xml<const N: usize> {
    tag: [u8; N],
    used: usize,
    state: State,
    quote: u8,
    depth: u16,
    pending: u8,
    last: u8,
}

impl<const N: usize> Xml<N> {
    pub const fn new() -> Self {
        Self {
            tag: [0; N],
            used: 0,
            state: State::Text,
            quote: 0,
            depth: 0,
            pending: 0,
            last: 0,
        }
    }

    pub fn complete(&self) -> bool {
        self.state == State::Text
    }

    pub fn feed(&mut self, byte: u8) -> Option<Event<'_>> {
        match self.state {
            State::Text => {
                if byte != b'<' {
                    return Some(Event::Byte(byte));
                }
                self.used = 0;
                self.last = 0;
                self.state = State::Tag;
            }
            State::Comment => {
                if byte == b'>' && self.pending == 2 {
                    self.state = State::Text;
                }
                self.pending = if byte == b'-' {
                    (self.pending + 1).min(2)
                } else {
                    0
                };
            }
            State::Cdata => {
                if byte == b']' && self.pending < 2 {
                    self.pending += 1;
                } else if byte == b'>' && self.pending == 2 {
                    self.pending = 0;
                    self.state = State::Text;
                } else if byte == b']' {
                    return Some(Event::Cdata(0, b']'));
                } else {
                    let count = core::mem::take(&mut self.pending);
                    return Some(Event::Cdata(count, byte));
                }
            }
            State::Tag => {
                if self.quote != 0 {
                    if self.quote == byte {
                        self.quote = 0;
                    }
                } else {
                    match byte {
                        b'\'' | b'"' => self.quote = byte,
                        b'[' if self.tag[0] == b'!' => self.depth = self.depth.saturating_add(1),
                        b']' => self.depth = self.depth.saturating_sub(1),
                        b'>' if self.depth == 0 => {
                            self.state = State::Text;
                            let tag = &self.tag[..self.used.min(N)];
                            if tag.is_empty() || matches!(tag[0], b'!' | b'?') {
                                return None;
                            }
                            return Some(Event::Markup(tag, self.last == b'/'));
                        }
                        _ => {}
                    }
                }
                if self.used < N {
                    self.tag[self.used] = byte;
                }
                self.used += 1;
                if !byte.is_ascii_whitespace() {
                    self.last = byte;
                }
                if self.used == 3 && self.tag.starts_with(b"!--") {
                    self.state = State::Comment;
                } else if self.used == 8 && self.tag.starts_with(b"![CDATA[") {
                    self.depth = 0;
                    self.state = State::Cdata;
                }
            }
        }
        None
    }
}

pub(super) fn local_name(tag: &[u8]) -> &[u8] {
    let word = tag
        .split(|b| b.is_ascii_whitespace() || *b == b'/')
        .next()
        .unwrap_or_default();
    word.rsplit(|b| *b == b':').next().unwrap_or_default()
}

pub(super) fn attr<'a>(tag: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let mut tail = tag.get(tag.iter().position(u8::is_ascii_whitespace)?..)?;
    loop {
        tail = tail.trim_ascii_start();
        let equal = tail.iter().position(|b| *b == b'=')?;
        let name = tail[..equal].trim_ascii_end();
        let value = tail[equal + 1..].trim_ascii_start();
        let (&quote, data) = value.split_first()?;
        if !matches!(quote, b'"' | b'\'') {
            return None;
        }
        let end = data.iter().position(|b| *b == quote)?;
        if name == key {
            return Some(&data[..end]);
        }
        tail = &data[end + 1..];
    }
}

pub(super) fn entity(name: &[u8]) -> Option<char> {
    Some(match name {
        b"amp" => '&',
        b"apos" => '\'',
        b"lt" => '<',
        b"gt" => '>',
        b"quot" => '"',
        b"nbsp" | b"ensp" | b"emsp" | b"thinsp" => ' ',
        b"shy" => '\u{ad}',
        b"mdash" => '—',
        b"ndash" => '–',
        b"minus" => '−',
        b"hellip" => '…',
        b"laquo" => '«',
        b"raquo" => '»',
        b"bdquo" => '„',
        b"ldquo" => '“',
        b"rdquo" => '”',
        b"lsquo" => '‘',
        b"rsquo" => '’',
        b"copy" => '©',
        b"reg" => '®',
        b"deg" => '°',
        b"times" => '×',
        b"bull" => '•',
        b"middot" => '·',
        b"sect" => '§',
        b"eacute" => 'é',
        b"euml" => 'ë',
        b"auml" => 'ä',
        b"ouml" => 'ö',
        b"uuml" => 'ü',
        _ => {
            let digits = name.strip_prefix(b"#")?;
            let (radix, digits) = if matches!(digits.first(), Some(b'x' | b'X')) {
                (16, &digits[1..])
            } else {
                (10, digits)
            };
            let value = u32::from_str_radix(core::str::from_utf8(digits).ok()?, radix).ok()?;
            char::from_u32(value).filter(|c| *c != '\0')?
        }
    })
}

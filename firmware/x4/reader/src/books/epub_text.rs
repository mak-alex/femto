//! Incremental XHTML text layout. Keep spaces pending until a visible scalar,
//! so an inline emphasis tag never splits a word or swallows the next space.
use super::xml::{Event, Xml, entity, local_name};

pub(super) struct Body {
    xml: Xml<80>,
    inside: bool,
    ended: bool,
    skip: Option<&'static [u8]>,
    raw: [u8; 24],
    have: usize,
    need: usize,
    gap: u8,
    started: bool,
}

impl Body {
    pub const fn new() -> Self {
        Self {
            xml: Xml::new(),
            inside: false,
            ended: false,
            skip: None,
            raw: [0; 24],
            have: 0,
            need: 0,
            gap: 0,
            started: false,
        }
    }
    pub fn complete(&self) -> bool {
        self.ended && !self.inside && self.xml.complete() && self.have == 0
    }

    fn tag(&mut self, tag: &[u8], empty: bool) -> Option<()> {
        if self.have != 0 {
            return None;
        }
        let closing = tag.starts_with(b"/");
        let name = local_name(tag.strip_prefix(b"/").unwrap_or(tag));
        if let Some(hidden) = self.skip {
            if closing && hidden.eq_ignore_ascii_case(name) {
                self.skip = None;
            }
            return Some(());
        }
        if name.eq_ignore_ascii_case(b"body") {
            if self.ended || closing != self.inside {
                return None;
            }
            self.inside = !closing && !empty;
            self.ended = !self.inside;
        } else if self.inside {
            for hidden in [
                b"script".as_slice(),
                b"style",
                b"svg",
                b"noscript",
                b"title",
                b"template",
            ] {
                if hidden.eq_ignore_ascii_case(name) && !closing && !empty {
                    self.skip = Some(hidden);
                    return Some(());
                }
            }
            let mut lower = [0; 12];
            if name.len() > lower.len() {
                return Some(());
            }
            let name = &mut lower[..name.len()];
            name.copy_from_slice(local_name(tag.strip_prefix(b"/").unwrap_or(tag)));
            name.make_ascii_lowercase();
            let gap = match &*name {
                b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6" | b"hr" | b"section" => 3,
                b"p" | b"div" | b"br" | b"li" | b"tr" | b"dt" | b"dd" | b"pre" | b"blockquote"
                | b"article" | b"aside" | b"figcaption" => 2,
                b"td" | b"th" => 1,
                _ => 0,
            };
            self.gap = self.gap.max(gap);
        }
        Some(())
    }

    fn scalar(&mut self, ch: char, out: &mut Output) -> Option<()> {
        if ch.is_whitespace() {
            self.gap = self.gap.max(1);
        } else if !matches!(ch, '\u{feff}' | '\u{ad}' | '\u{200b}') {
            if ch == '\0' {
                return None;
            }
            if self.started {
                match self.gap {
                    1 => out.append(b" ")?,
                    2 => out.append(b"\n")?,
                    3 => out.append(b"\n\n")?,
                    _ => {}
                }
            }
            self.gap = 0;
            self.started = true;
            let mut buf = [0; 4];
            out.append(ch.encode_utf8(&mut buf).as_bytes())?;
        }
        Some(())
    }

    fn byte(&mut self, byte: u8, cdata: bool, out: &mut Output) -> Option<()> {
        if self.have == 0 {
            self.need = match byte {
                b'&' if !cdata => 0,
                0..=127 => return self.scalar(byte as char, out),
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => return None,
            };
        } else if self.need == 0 && byte == b';' {
            let name = &self.raw[1..self.have];
            if let Some(ch) = entity(name) {
                self.have = 0;
                return self.scalar(ch, out);
            }
            if name.starts_with(b"#") {
                return None;
            }
            // Preserve an unfamiliar named entity literally. Never resolve
            // an external reference or expand declarations from a DTD.
            for i in 0..self.have {
                self.scalar(self.raw[i] as char, out)?;
            }
            self.have = 0;
            return self.scalar(';', out);
        } else if self.need == 0 && !(byte.is_ascii_alphanumeric() || byte == b'#') {
            return None;
        }
        *self.raw.get_mut(self.have)? = byte;
        self.have += 1;
        if self.have == self.need {
            let ch = core::str::from_utf8(&self.raw[..self.have])
                .ok()?
                .chars()
                .next()?;
            self.have = 0;
            return self.scalar(ch, out);
        }
        Some(())
    }

    pub fn push(&mut self, data: &[u8], mut emit: impl FnMut(&[u8]) -> Option<()>) -> Option<()> {
        let mut out = Output {
            data: [0; 256],
            len: 0,
            emit: &mut emit,
        };
        for &byte in data {
            match self.xml.feed(byte) {
                Some(Event::Markup(tag, empty)) => {
                    // Only the local tag name matters in XHTML. Even an
                    // embedded image with a large data URI has bounded cost.
                    let mut mark = [0; 80];
                    mark[..tag.len()].copy_from_slice(tag);
                    let n = tag.len();
                    self.tag(&mark[..n], empty)?;
                }
                Some(Event::Byte(byte)) if self.inside && self.skip.is_none() => {
                    self.byte(byte, false, &mut out)?
                }
                Some(Event::Cdata(n, byte)) if self.inside && self.skip.is_none() => {
                    for _ in 0..n {
                        self.byte(b']', true, &mut out)?;
                    }
                    self.byte(byte, true, &mut out)?;
                }
                _ => {}
            }
        }
        out.flush()
    }
}

struct Output<'a> {
    data: [u8; 256],
    len: usize,
    emit: &'a mut dyn FnMut(&[u8]) -> Option<()>,
}

impl Output<'_> {
    fn append(&mut self, bytes: &[u8]) -> Option<()> {
        if self.len + bytes.len() > self.data.len() {
            self.flush()?;
        }
        self.data[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Some(())
    }
    fn flush(&mut self) -> Option<()> {
        if self.len > 0 {
            (self.emit)(&self.data[..self.len])?;
            self.len = 0;
        }
        Some(())
    }
}

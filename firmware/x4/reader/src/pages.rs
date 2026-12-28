//! Byte positions in the logical UTF-8 stream. A small history makes a turn
//! reversible without retaining page images, even on multi-megabyte books.
use crate::books::{Books, WINDOW};
use crate::graphics::{BODY, Canvas, Font};

const WIDTH: usize = 432;
const ROWS: [usize; 3] = [24, 20, 16];
const LEADING: [usize; 3] = [28, 34, 42];

/// Exclude a partial code point at the end of a non-final read. Reject
/// malformed bytes rather than writing a progress record for a broken page.
fn valid_prefix(bytes: &[u8], eof: bool) -> Option<&str> {
    match core::str::from_utf8(bytes) {
        Ok(text) => Some(text),
        Err(e) if !eof && e.error_len().is_none() => {
            core::str::from_utf8(&bytes[..e.valid_up_to()]).ok()
        }
        Err(_) => None,
    }
}

/// Returns the next visible line and number of source bytes it consumed.
/// Newlines, including CRLF, belong to the preceding line. A word that is
/// wider than the column is split at a Unicode scalar boundary.
pub fn line(text: &str, font: Font, width: usize) -> (&str, usize) {
    let mut advance = 0;
    let mut space = None;
    for (i, c) in text.char_indices() {
        if c == '\n' || c == '\r' {
            let count = if text[i..].starts_with("\r\n") { 2 } else { 1 };
            return (text[..i].trim_end(), i + count);
        }
        if matches!(c, ' ' | '\t') {
            space = Some(i + c.len_utf8());
        }
        advance += font.advance(c);
        if advance > width && i > 0 {
            let end = space.unwrap_or(i);
            return (text[..end].trim_end(), end);
        }
    }
    (text.trim_end(), text.len())
}

fn page_end(mut text: &str, size: usize) -> usize {
    let len = text.len();
    for _ in 0..ROWS[size] {
        if text.is_empty() {
            break;
        }
        text = &text[line(text, BODY[size], WIDTH).1..];
    }
    len - text.len()
}

// After a restart or a font change we don't have the preceding page boundary.
// Reflow the preceding window once, keeping only the last screen of offsets.
fn last_page(text: &str, size: usize) -> usize {
    let mut starts = [0; 24];
    let mut start = 0;
    let mut count = 0;
    while start < text.len() {
        starts[count % ROWS[size]] = start;
        start += line(&text[start..], BODY[size], WIDTH).1;
        count += 1;
    }
    if count <= ROWS[size] {
        0
    } else {
        starts[count % ROWS[size]]
    }
}

struct History {
    items: [u32; 64],
    count: usize,
}
impl History {
    const fn new() -> Self {
        Self {
            items: [0; 64],
            count: 0,
        }
    }
    fn push(&mut self, pos: u32) {
        if self.count == self.items.len() {
            self.items.copy_within(1.., 0);
            self.count -= 1;
        }
        self.items[self.count] = pos;
        self.count += 1;
    }
    fn pop(&mut self) -> Option<u32> {
        self.count = self.count.checked_sub(1)?;
        Some(self.items[self.count])
    }
}

pub struct Page {
    bytes: [u8; WINDOW],
    consumed: usize,
    pub start: u32,
    pub next: u32,
    older: History,
    newer: History,
}
impl Page {
    pub const fn new() -> Self {
        Self {
            bytes: [0; WINDOW],
            consumed: 0,
            start: 0,
            next: 0,
            older: History::new(),
            newer: History::new(),
        }
    }

    fn fill(&mut self, books: &mut Books, start: u32, end: u32) -> Option<usize> {
        let len = (end.checked_sub(start)? as usize).min(WINDOW);
        let mut used = 0;
        while used < len {
            let n = books.read(start + used as u32, &mut self.bytes[used..len]);
            if n == 0 || n > len - used {
                return None;
            }
            used += n;
        }
        Some(len)
    }

    fn load(&mut self, books: &mut Books, start: u32, end: u32, size: usize) -> Option<()> {
        let len = self.fill(books, start, end)?;
        let text = valid_prefix(&self.bytes[..len], start + len as u32 == end)?;
        if text.is_empty() {
            return None;
        }
        let consumed = page_end(text, size);
        // A CRLF split by the read window must not add a blank line.
        if consumed == len && self.bytes[consumed - 1] == b'\r' && start + (consumed as u32) < end {
            let mut b = [0];
            if books.read(start + consumed as u32, &mut b) == 1 && b[0] == b'\n' {
                self.next = start + consumed as u32 + 1;
            } else {
                self.next = start + consumed as u32;
            }
        } else {
            self.next = start + consumed as u32;
        }
        // The BOM belongs to the input position and is invisible to the renderer.
        self.start = start;
        self.consumed = consumed;
        Some(())
    }

    pub fn jump(&mut self, books: &mut Books, start: u32, size: usize) -> Option<()> {
        self.older.count = 0;
        self.newer.count = 0;
        let start = books.prepare(start)?;
        self.load(books, start, books.size(), size)
    }

    pub fn turn(&mut self, books: &mut Books, forward: bool, size: usize) -> Option<()> {
        let mut old = self.start;
        if forward {
            let mut start = self.next;
            if !books.following(start)? {
                if !books.adjacent(true)? {
                    return Some(());
                }
                start = books.base();
                self.newer.count = 0;
            }
            self.older.push(old);
            let end = self.newer.pop().unwrap_or(books.size());
            self.load(books, start, end, size)
        } else {
            let previous = self.older.pop();
            if old == books.base() {
                if let Some(pos) = previous {
                    let start = books.prepare(pos)?;
                    self.newer.count = 0;
                    return self.load(books, start, books.size(), size);
                }
                if !books.adjacent(false)? {
                    return Some(());
                }
                old = books.size();
                self.newer.count = 0;
            } else {
                self.newer.push(self.next);
            }
            let begin = if let Some(off) = previous {
                off
            } else {
                let mut from = old.saturating_sub(WINDOW as u32).max(books.base());
                let n = self.fill(books, from, old)?;
                let mut raw = &self.bytes[..n];
                while raw.first().is_some_and(|c| c & 0xc0 == 0x80) {
                    raw = &raw[1..];
                    from += 1;
                }
                let text = valid_prefix(raw, true)?;
                from + last_page(text, size) as u32
            };
            self.load(books, begin, old, size)
        }
    }

    pub fn draw(&self, d: &mut Canvas<'_>, size: usize) {
        let mut text = core::str::from_utf8(&self.bytes[..self.consumed]).unwrap_or("");
        for i in 0..ROWS[size] {
            if text.is_empty() {
                break;
            }
            let (part, used) = line(text, BODY[size], WIDTH);
            d.text(
                24,
                53 + [21, 25, 30][size] + i * LEADING[size],
                BODY[size],
                part,
                false,
            );
            text = &text[used..];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        assert_eq!(line("one\r\ntwo", BODY[0], WIDTH), ("one", 5));
        assert_eq!(line("\n", BODY[0], WIDTH), ("", 1));
        let s = "Әліппе";
        for n in 1..s.len() {
            let cut = &s.as_bytes()[..n];
            assert_eq!(valid_prefix(cut, false).unwrap().len(), n - (n % 2));
            assert_eq!(valid_prefix(cut, true).is_some(), n % 2 == 0);
        }
        assert!(valid_prefix(&[0xff, b'a'], false).is_none());
    }
    #[test]
    fn no_word_or_unicode_scalar_lost() {
        for (size, &face) in BODY.iter().enumerate() {
            let text = ("Алматы қаласы. Ыстық ықылас. Привет, мир!\r\n".to_owned()
                + &"Ң".repeat(100)
                + "\n")
                .repeat(80);
            let mut rest = text.as_str();
            let mut words = String::new();
            while !rest.is_empty() {
                let end = page_end(rest, size);
                assert!(end > 0 && rest.is_char_boundary(end));
                let mut page = &rest[..end];
                while !page.is_empty() {
                    let (line, used) = line(page, face, WIDTH);
                    assert!(face.width(line) <= WIDTH);
                    words.extend(line.chars().filter(|c| !c.is_whitespace()));
                    page = &page[used..];
                }
                rest = &rest[end..];
            }
            assert_eq!(words, text.split_whitespace().collect::<String>());
        }
    }
}

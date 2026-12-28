//! Read-only BFPE v3 (Picco OPUB). Resolve a single chapter descriptor,
//! then walk the paragraph, run and text regions with independent SD windows.
use super::File;
use core::ops::Range;

const HEADER: u32 = 104;
const MAX_FILE: u32 = 128 * 1024 * 1024;

fn word(bytes: &[u8], pos: usize) -> Option<u32> {
    let n = u32::from_le_bytes(bytes.get(pos..pos + 4)?.try_into().ok()?);
    (n <= MAX_FILE).then_some(n)
}

fn range(bytes: &[u8], pos: usize, limit: u32) -> Option<Range<u32>> {
    let start = word(bytes, pos)?;
    let end = start + word(bytes, pos + 4)?;
    (end <= limit).then_some(start..end)
}

fn read_at(file: &mut File, pos: u32, data: &mut [u8]) -> Option<()> {
    (file.seek(pos) && file.fill(data) == data.len()).then_some(())
}

pub(super) struct Index {
    size: u32,
    directory: u32,
    chapters: u16,
}

pub(super) fn open(file: &mut File) -> Option<Index> {
    let size = file.size()?;
    if !(256..=MAX_FILE).contains(&size) {
        return None;
    }
    let mut h = [0; HEADER as usize];
    read_at(file, 0, &mut h)?;
    if word(&h, 0)? != 36
        || word(&h, 36)? != 28
        || &h[40..48] != b"\0\x01\0\x03BFPE"
        || word(&h, 96)? != size
        || word(&h, 100)? != 0
    {
        return None;
    }
    range(&h, 48, size)?;
    for pos in [56, 64, 80] {
        let dir = range(&h, pos, size)?;
        if dir.len() > 4096 * 8 || dir.len() % 8 != 0 {
            return None;
        }
    }
    let dir = range(&h, 64, size)?;
    if dir.start < 256 || dir.is_empty() {
        return None;
    }
    Some(Index {
        size,
        directory: dir.start,
        chapters: (dir.len() / 8) as u16,
    })
}

impl Index {
    pub fn len(&self) -> u16 {
        self.chapters
    }

    fn entry(&self, file: &mut File, n: u16) -> Option<Range<u32>> {
        let mut data = [0; 8];
        read_at(file, self.directory + u32::from(n) * 8, &mut data)?;
        let entry = range(&data, 0, self.size)?;
        (entry.start >= 256 && (56..=128).contains(&entry.len())).then_some(entry)
    }

    pub fn reader(&self, file: &mut File, n: u16) -> Option<Stream> {
        if n >= self.chapters {
            return None;
        }
        let start = if n == 0 {
            256
        } else {
            self.entry(file, n - 1)?.end.next_multiple_of(8)
        };
        let entry = self.entry(file, n)?;
        let body_len = entry.start.checked_sub(start)?;
        let mut data = [0; 128];
        let buf = &mut data[..entry.len()];
        read_at(file, entry.start, buf)?;
        let desc = buf.get(word(buf, 0)? as usize..)?;
        if word(desc, 8)? != start || word(desc, 12)? != body_len {
            return None;
        }
        let para = range(desc, 16, body_len)?;
        let runs = range(desc, 40, body_len)?;
        let count = word(desc, 48)?;
        let items = word(desc, 52)?;
        if count == 0
            || count > 65536
            || items > 262144
            || para.len() != count as usize * 20
            || runs.len() != items as usize * 8
            || runs.start < para.end
            || runs.end != body_len
        {
            return None;
        }
        Some(Stream {
            paragraphs: Window::new(),
            runs: Window::new(),
            text: Window::new(),
            para: start + para.start..start + para.end,
            table: start + runs.start,
            total: items,
            index: 0,
            limit: 0,
            chapter: start,
            last: start,
            text_limit: start + para.start,
            pending: 0..0,
            newline: false,
            printed: false,
        })
    }
}

// Each window moves forward independently. A new page in the same paragraph
// usually reuses all three without another seek or descriptor parse.
struct Window<const N: usize> {
    bytes: [u8; N],
    valid: Range<u32>,
}
impl<const N: usize> Window<N> {
    fn new() -> Self {
        Self {
            bytes: [0; N],
            valid: 0..0,
        }
    }
    fn get(&mut self, file: &mut File, at: u32, len: usize) -> Option<&[u8]> {
        if at < self.valid.start || at + len as u32 > self.valid.end {
            if !file.seek(at) {
                return None;
            }
            let n = file.fill(&mut self.bytes);
            self.valid = at..at + n as u32;
            if n < len {
                return None;
            }
        }
        let offset = (at - self.valid.start) as usize;
        self.bytes.get(offset..offset + len)
    }
}

pub(super) struct Stream {
    paragraphs: Window<320>,
    runs: Window<256>,
    text: Window<768>,
    para: Range<u32>,
    table: u32,
    total: u32,
    index: u32,
    limit: u32,
    chapter: u32,
    last: u32,
    text_limit: u32,
    pending: Range<u32>,
    newline: bool,
    printed: bool,
}
const _: () = assert!(size_of::<Stream>() <= 1536);

impl Stream {
    // All relative pointers are local to one run, even for nested link labels.
    fn follow(&mut self, file: &mut File, at: u32, end: u32) -> Option<u32> {
        if at + 4 > end {
            return None;
        }
        let target = at + word(self.text.get(file, at, 4)?, 0)?;
        (target < end).then_some(target)
    }

    fn advance(&mut self, file: &mut File) -> Option<bool> {
        if self.index == self.limit {
            if self.para.is_empty() {
                return (self.index == self.total).then_some(false);
            }
            let p = self.paragraphs.get(file, self.para.start, 20)?;
            let span = range(p, 12, self.total)?;
            if word(p, 0)? != 1 || span.start != self.index || span.is_empty() {
                return None;
            }
            self.para.start += 20;
            self.limit = span.end;
            self.newline = self.printed;
            self.printed = false;
        }
        let entry = self.runs.get(file, self.table + self.index * 8, 8)?;
        let r = range(entry, 0, self.text_limit - self.chapter)?;
        let start = self.chapter + r.start;
        let end = self.chapter + r.end;
        if start < self.last || r.is_empty() || r.len() > 4096 {
            return None;
        }
        self.last = end;
        self.index += 1;
        let record = self.follow(file, start, end)?;
        if record + 12 > end {
            return None;
        }
        let kind = self.text.get(file, record + 7, 1)?[0];
        let mut body = self.follow(file, record + 8, end)?;
        match kind {
            1 => {}
            2 => return Some(true), // Inline image, omitted in monochrome text.
            3 => {
                self.newline = true;
                return Some(true);
            }
            4 => body = self.follow(file, body + 16, end)?,
            _ => return None,
        }
        let string = self.follow(file, body + 4, end)?;
        if string + 4 > end {
            return None;
        }
        let length = word(self.text.get(file, string, 4)?, 0)?;
        let stop = string + 4 + length;
        if stop > end {
            return None;
        }
        self.pending = string + 4..stop;
        Some(true)
    }

    pub fn read(&mut self, file: &mut File, out: &mut [u8]) -> Option<usize> {
        if out.is_empty() {
            return None;
        }
        let mut used = 0;
        while used < out.len() {
            if self.newline {
                out[used] = b'\n';
                self.newline = false;
                used += 1;
            } else if !self.pending.is_empty() {
                let n = (out.len() - used).min(self.pending.len()).min(768);
                let bytes = self.text.get(file, self.pending.start, n)?;
                out[used..used + n].copy_from_slice(bytes);
                self.pending.start += n as u32;
                used += n;
                self.printed = true;
            } else if !self.advance(file)? {
                break;
            }
        }
        Some(used)
    }
}

#[cfg(test)]
mod tests {
    use super::super::archive::file;
    use super::*;
    fn example() -> Vec<u8> {
        // One text run (32 bytes) followed by its paragraph and run tables.
        let mut b = vec![0; 384];
        for (pos, value) in [
            (0, 36u32),
            (36, 28),
            (64, 376),
            (68, 8),
            (96, 384),
            (256, 4),
            (268, 4),
            (276, 4),
            (280, 4),
            (288, 1),
            (304, 1),
            (312, 32),
            (316, 4),
            (328, 256),
            (332, 60),
            (336, 32),
            (340, 20),
            (360, 52),
            (364, 8),
            (368, 1),
            (372, 1),
            (376, 316),
            (380, 60),
        ] {
            b[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
        }
        b[40..48].copy_from_slice(b"\0\x01\0\x03BFPE");
        b[267] = 1;
        b[284..288].copy_from_slice("Қа".as_bytes());
        b
    }

    #[test]
    fn indexed_text_pauses_at_byte_boundaries() {
        let mut f = file(&example());
        let index = open(&mut f).unwrap();
        assert_eq!(index.len(), 1);
        assert!(index.reader(&mut f, 1).is_none());
        let mut stream = index.reader(&mut f, 0).unwrap();
        let mut out = [0; 4];
        for byte in &mut out {
            assert_eq!(stream.read(&mut f, core::slice::from_mut(byte)), Some(1));
        }
        assert_eq!(&out, "Қа".as_bytes());
        assert_eq!(stream.read(&mut f, &mut out), Some(0));
    }

    #[test]
    fn corrupt_descriptor_and_run_offsets_are_rejected() {
        for pos in [
            40, 64, 68, 96, 256, 267, 268, 280, 288, 304, 312, 316, 328, 340, 368, 376,
        ] {
            let mut data = example();
            data[pos] = 255;
            let mut f = file(&data);
            assert!(
                open(&mut f)
                    .and_then(|index| index.reader(&mut f, 0))
                    .and_then(|mut s| s.read(&mut f, &mut [0; 256]))
                    .is_none(),
                "{pos}"
            );
        }
    }
}

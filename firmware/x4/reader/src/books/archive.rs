//! ZIP32 from an already open SD file. Member names are opaque archive keys.
//! No filenames are passed to the OS, and a reader owns its dictionary until drop.
use super::File;
use miniz_oxide::inflate::{
    TINFLStatus,
    core::{DecompressorOxide, decompress, inflate_flags::TINFL_FLAG_HAS_MORE_INPUT},
};

const MIB: u32 = 1024 * 1024;
const MAX_FILE: u32 = 128 * MIB;
const MEMBER: u32 = 32 * MIB;
const NAME: usize = 511;
const CENTRAL_HEADER: usize = 46;
const DIRECTORY_WINDOW: usize = 4096;
const SECTOR: u32 = 512;
const WINDOW: usize = 32768;
const INPUT: usize = 2048;

fn short(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}
fn word(data: &[u8], at: usize) -> u32 {
    u32::from(short(data, at)) | (u32::from(short(data, at + 2)) << 16)
}
fn read_at(file: &mut File, pos: u32, data: &mut [u8]) -> Option<()> {
    (file.seek(pos) && file.fill(data) == data.len()).then_some(())
}

// ZIP CRC-32 (ISO-HDLC). 'previous' is zero for the first chunk.
pub(super) fn crc32(previous: u32, bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut result = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut crc = i as u32;
            let mut j = 0;
            while j < 8 {
                crc = (crc >> 1) ^ (0xedb88320 * (crc & 1));
                j += 1;
            }
            result[i] = crc;
            i += 1;
        }
        result
    };
    let mut crc = !previous;
    for byte in bytes {
        crc = (crc >> 8) ^ TABLE[usize::from(crc as u8 ^ byte)];
    }
    !crc
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Member {
    pub offset: u32,
    pub size: u32,
    pub crc: u32,
}

struct Record {
    member: Member,
    next: u32,
    local: u32,
    flags: u16,
    method: u16,
    packed: u32,
    name_len: usize,
}

pub(super) struct Archive<'a> {
    file: &'a mut File,
    base: u32,
    end: u32,
    count: u16,
}
impl<'a> Archive<'a> {
    pub fn new(file: &'a mut File) -> Option<Self> {
        let size = file.size()?;
        if !(22..=MAX_FILE).contains(&size) {
            return None;
        }
        // Search the bounded ZIP comment backwards with overlapping headers.
        let mut block = [0; 512];
        let mut end = size;
        let earliest = size.saturating_sub(22 + u16::MAX as u32);
        loop {
            let start = end.saturating_sub(512).max(earliest);
            let data = &mut block[..(end - start) as usize];
            read_at(file, start, data)?;
            for at in (0..=data.len() - 22).rev() {
                let e = &data[at..];
                if !e.starts_with(b"PK\x05\x06")
                    || start + at as u32 + 22 + u32::from(short(e, 20)) != size
                {
                    continue;
                }
                let base = word(e, 16);
                let end = start + at as u32;
                let count = short(e, 10);
                if word(e, 4) != 0
                    || short(e, 8) != count
                    || !(1..=2048).contains(&count)
                    || base.checked_add(word(e, 12))? != end
                    || word(e, 12) < u32::from(count) * 46
                {
                    return None;
                }
                return Some(Self {
                    file,
                    base,
                    end,
                    count,
                });
            }
            if start == earliest {
                return None;
            }
            end = start + 21;
        }
    }

    fn record(&self, pos: u32, bytes: &[u8]) -> Option<Record> {
        if pos < self.base || pos > self.end.checked_sub(CENTRAL_HEADER as u32)? {
            return None;
        }
        let h = bytes.get(..CENTRAL_HEADER)?;
        let method = short(h, 10);
        let flags = short(h, 8);
        let packed = word(h, 20);
        let size = word(h, 24);
        let local = word(h, 42);
        let len = usize::from(short(h, 28));
        let next = pos
            + CENTRAL_HEADER as u32
            + len as u32
            + u32::from(short(h, 30))
            + u32::from(short(h, 32));
        if !h.starts_with(b"PK\x01\x02")
            || !matches!(method, 0 | 8)
            || flags & !0x080e != 0
            || short(h, 34) != 0
            || !matches!(short(h, 40) >> 12, 0 | 4 | 8)
            || len == 0
            || len > NAME
            || next > self.end
            || size > MEMBER
            || packed > MEMBER
            || (method == 0 && packed != size)
            || (method == 8 && packed == 0)
            || size > packed.saturating_mul(200).max(4096)
            || local.checked_add(30 + len as u32 + packed)? > self.base
        {
            return None;
        }
        let key = bytes.get(CENTRAL_HEADER..CENTRAL_HEADER + len)?;
        let path = core::str::from_utf8(key).ok()?;
        if path.contains(['\\', ':'])
            || path.chars().any(char::is_control)
            || path
                .strip_suffix('/')
                .unwrap_or(path)
                .split('/')
                .any(|x| matches!(x, "" | "." | ".."))
        {
            return None;
        }
        Some(Record {
            member: Member {
                offset: pos,
                size,
                crc: word(h, 16),
            },
            next,
            local,
            flags,
            method,
            packed,
            name_len: len,
        })
    }

    // Keep a sector-aligned window on the stack only during a directory pass.
    // The complete header and name fit even when they straddle a sector. Long
    // ZIP comments and extra fields are skipped via the validated next offset.
    #[inline(never)]
    pub fn for_each(&mut self, mut visit: impl FnMut(&str, Member) -> Option<()>) -> Option<()> {
        let mut page = [0; DIRECTORY_WINDOW];
        let mut start = 0;
        let mut end = 0;
        let mut pos = self.base;
        let mut expanded = 0u32;
        for _ in 0..self.count {
            if end == 0 || (end < self.end && pos + (CENTRAL_HEADER + NAME) as u32 > end) {
                start = pos / SECTOR * SECTOR;
                end = (start + DIRECTORY_WINDOW as u32).min(self.end);
                read_at(self.file, start, &mut page[..(end - start) as usize])?;
            }
            let bytes = &page[(pos - start) as usize..(end - start) as usize];
            let entry = self.record(pos, bytes)?;
            expanded = expanded.checked_add(entry.member.size)?;
            if expanded > MAX_FILE {
                return None;
            }
            visit(
                core::str::from_utf8(&bytes[CENTRAL_HEADER..CENTRAL_HEADER + entry.name_len])
                    .ok()?,
                entry.member,
            )?;
            pos = entry.next;
        }
        (pos == self.end).then_some(())
    }

    pub fn find(&mut self, key: &str) -> Option<Member> {
        let mut found = None;
        self.for_each(|path, entry| {
            if path == key && found.replace(entry).is_some() {
                return None;
            }
            Some(())
        })?;
        found
    }

    pub fn reader_at(&mut self, offset: u32) -> Option<(Member, Stream)> {
        if offset < self.base || offset >= self.end {
            return None;
        }
        let mut bytes = [0; CENTRAL_HEADER + NAME];
        let n = bytes.len().min((self.end - offset) as usize);
        read_at(self.file, offset, &mut bytes[..n])?;
        let entry = self.record(offset, &bytes[..n])?;
        let member = entry.member;
        let name = &bytes[CENTRAL_HEADER..CENTRAL_HEADER + entry.name_len];
        let mut h = [0; 30];
        read_at(self.file, entry.local, &mut h)?;
        let start = entry.local + 30 + entry.name_len as u32 + u32::from(short(&h, 28));
        // Bit 3 permits a trailing data descriptor. Sizes and CRC in the
        // central directory are authoritative and independently checked.
        if !h.starts_with(b"PK\x03\x04")
            || short(&h, 6) != entry.flags
            || short(&h, 8) != entry.method
            || usize::from(short(&h, 26)) != entry.name_len
            || start + entry.packed > self.base
            || (entry.flags & 8 == 0
                && (word(&h, 14) != member.crc
                    || word(&h, 18) != entry.packed
                    || word(&h, 22) != member.size))
        {
            return None;
        }
        let mut raw = [0; NAME];
        if self.file.fill(&mut raw[..entry.name_len]) != entry.name_len
            || &raw[..entry.name_len] != name
        {
            return None;
        }
        Some((member, Stream::new(start, entry)?))
    }

    pub fn reader(&mut self, member: Member) -> Option<Stream> {
        let (actual, stream) = self.reader_at(member.offset)?;
        (actual == member).then_some(stream)
    }

    pub fn stream(
        &mut self,
        member: Member,
        mut emit: impl FnMut(&[u8]) -> Option<()>,
    ) -> Option<()> {
        let mut source = self.reader(member)?;
        loop {
            let bytes = source.next(self.file)?;
            if bytes.is_empty() {
                return Some(());
            }
            emit(bytes)?;
        }
    }
}

// The 24 KiB reader stack cannot hold a DEFLATE history or Huffman tables.
// The board serializes all Rust calls on app_main. A second live decoder
// cannot borrow the scratch space until the first has been dropped.
struct Scratch {
    dict: [u8; WINDOW],
    input: [u8; INPUT],
    state: Option<DecompressorOxide>,
}
const _: () = assert!(size_of::<Scratch>() <= 55 * 1024);

impl Scratch {
    const fn new() -> Self {
        Self {
            dict: [0; WINDOW],
            input: [0; INPUT],
            state: None,
        }
    }
}

#[cfg(target_os = "none")]
type Buffer = &'static mut Scratch;
#[cfg(not(target_os = "none"))]
type Buffer = Box<Scratch>;

#[cfg(target_os = "none")]
static mut BUSY: bool = false;

pub(super) struct Stream {
    buf: Buffer,
    address: u32,
    unread: u32,
    available: core::ops::Range<usize>,
    cursor: usize,
    chunk: core::ops::Range<usize>,
    remaining: u32,
    crc: u32,
    expected: u32,
    deflated: bool,
    done: bool,
    failed: bool,
}

#[cfg(target_os = "none")]
impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: See Stream::new. No code can run between this write and
        // the end of the exclusive borrow on this single reader task.
        unsafe { BUSY = false };
    }
}

impl Stream {
    fn new(address: u32, entry: Record) -> Option<Self> {
        #[cfg(target_os = "none")]
        let buf = {
            static mut SPACE: Scratch = Scratch::new();
            // SAFETY: The firmware ABI allows only serialized calls from
            // app_main. BUSY rules out reentrant opens from an emit callback.
            unsafe {
                if BUSY {
                    return None;
                }
                BUSY = true;
                &mut *core::ptr::addr_of_mut!(SPACE)
            }
        };
        #[cfg(not(target_os = "none"))]
        let mut buf = Box::new(Scratch::new());
        let deflated = entry.method == 8;
        if deflated {
            // Malformed distances must never expose an earlier book.
            buf.dict.fill(0);
            buf.state
                .get_or_insert_with(DecompressorOxide::default)
                .init();
        }
        Some(Self {
            buf,
            address,
            unread: entry.packed,
            available: 0..0,
            cursor: 0,
            chunk: 0..0,
            remaining: entry.member.size,
            crc: 0,
            expected: entry.member.crc,
            deflated,
            done: false,
            failed: false,
        })
    }

    fn pull(&mut self, file: &mut File) -> Option<core::ops::Range<usize>> {
        if !self.deflated {
            let n = (self.unread as usize).min(WINDOW);
            if n > 0 {
                read_at(file, self.address, &mut self.buf.dict[..n])?;
                self.address += n as u32;
                self.unread -= n as u32;
            }
            self.done = self.unread == 0;
            return Some(0..n);
        }
        loop {
            if self.available.is_empty() && self.unread != 0 {
                let n = (self.unread as usize).min(INPUT);
                read_at(file, self.address, &mut self.buf.input[..n])?;
                self.address += n as u32;
                self.unread -= n as u32;
                self.available = 0..n;
            }
            let start = self.cursor;
            let buf = &mut *self.buf;
            let flags = if self.unread != 0 {
                TINFL_FLAG_HAS_MORE_INPUT
            } else {
                0
            };
            let (status, consumed, produced) = decompress(
                buf.state.as_mut()?,
                &buf.input[self.available.clone()],
                &mut buf.dict,
                start,
                flags,
            );
            self.available.start += consumed;
            let end = start + produced;
            self.cursor = end % WINDOW;
            match status {
                TINFLStatus::Done if self.unread == 0 && self.available.is_empty() => {
                    self.done = true
                }
                TINFLStatus::NeedsMoreInput if self.unread != 0 && self.available.is_empty() => {}
                TINFLStatus::HasMoreOutput if produced != 0 => {}
                _ => return None,
            }
            if produced != 0 || self.done {
                return Some(start..end);
            }
        }
    }

    /// Returns a borrowed page fragment. Empty means verified EOF. Errors
    /// poison the stream, including a truncated member or a bad final CRC.
    pub fn next(&mut self, file: &mut File) -> Option<&[u8]> {
        self.chunk = 0..0;
        if self.failed {
            return None;
        }
        if self.done {
            return Some(&[]);
        }
        self.failed = true;
        let range = self.pull(file)?;
        self.remaining = self.remaining.checked_sub(range.len() as u32)?;
        let bytes = &self.buf.dict[range.clone()];
        self.crc = crc32(self.crc, bytes);
        if (self.done && self.remaining != 0) || (self.remaining == 0 && self.crc != self.expected)
        {
            return None;
        }
        self.failed = false;
        self.chunk = range;
        Some(bytes)
    }

    pub fn chunk(&self) -> &[u8] {
        &self.buf.dict[self.chunk.clone()]
    }

    /// Read at most one fragment, retaining its unused suffix without
    /// copying the rest of the chapter or holding a borrow of the card.
    pub fn read(&mut self, file: &mut File, out: &mut [u8]) -> Option<usize> {
        if out.is_empty() {
            return None;
        }
        if self.chunk.is_empty() {
            self.next(file)?;
        }
        let n = out.len().min(self.chunk.len());
        out[..n].copy_from_slice(&self.chunk()[..n]);
        self.chunk.start += n;
        Some(n)
    }
}

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
#[cfg(test)]
pub(super) use tests::{file, fixture};

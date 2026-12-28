//! Native EPUB 2/3 navigation. Only container.xml and the OPF are inflated on
//! open. Each spine position then seeks directly to its ZIP directory entry.
//! No extracted filenames or URIs ever reach the filesystem.
use super::{
    File,
    archive::{Archive, Member, Stream},
};
#[path = "epub_xml.rs"]
mod xml;
use xml::{Event, Xml, attr, entity, local_name};
#[path = "epub_text.rs"]
mod text;
use text::Body;

const LIMIT: usize = 768;
const PATH: usize = 511;

pub(super) struct Index {
    offsets: [u32; LIMIT],
    count: u16,
}

impl Index {
    pub fn len(&self) -> u16 {
        self.count
    }

    pub fn reader(&self, source: &mut File, index: u16) -> Option<Chapter> {
        if index >= self.count {
            return None;
        }
        let mut zip = Archive::new(source)?;
        let (member, stream) = zip.reader_at(self.offsets[usize::from(index)])?;
        Some(Chapter {
            stream,
            body: Body::new(),
            cursor: 0,
            size: member.size,
        })
    }
}

pub(super) struct Chapter {
    stream: Stream,
    body: Body,
    cursor: usize,
    size: u32,
}

impl Chapter {
    /// Upper estimate for progress while the final text length is unknown.
    pub fn estimate(&self) -> u32 {
        self.size
    }

    /// Read a bounded piece of markup. A successful false indicates verified
    /// EOF, including for an empty cover. Drop on error or to switch books.
    pub fn next(
        &mut self,
        source: &mut File,
        emit: impl FnMut(&[u8]) -> Option<()>,
    ) -> Option<bool> {
        if self.cursor == self.stream.chunk().len() {
            if self.stream.next(source)?.is_empty() {
                return self.body.complete().then_some(false);
            }
            self.cursor = 0;
        }
        let data = self.stream.chunk();
        let end = data.len().min(self.cursor + 4096);
        self.body.push(&data[self.cursor..end], emit)?;
        self.cursor = end;
        Some(true)
    }
}

fn unescape(mut input: &[u8], output: &mut [u8]) -> Option<usize> {
    let mut pos = 0;
    while let Some((&byte, tail)) = input.split_first() {
        input = tail;
        if byte == b'&' {
            let end = tail.iter().position(|b| *b == b';')?;
            let mut buf = [0; 4];
            let entity = entity(&tail[..end])?.encode_utf8(&mut buf).as_bytes();
            output
                .get_mut(pos..pos + entity.len())?
                .copy_from_slice(entity);
            pos += entity.len();
            input = &tail[end + 1..];
        } else {
            *output.get_mut(pos)? = byte;
            pos += 1;
        }
    }
    let value = core::str::from_utf8(&output[..pos]).ok()?;
    (!value.is_empty() && !value.chars().any(char::is_control)).then_some(pos)
}

// Resolve relative URI paths after removing query/fragment. Percent-encoded
// path components must obey the same root boundary as unescaped ones.
fn resolve(base: &[u8], href: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut buf = [0; PATH * 3];
    let n = unescape(href, &mut buf)?;
    let mut path = buf[..n].split(|b| matches!(b, b'?' | b'#')).next()?;
    if path.is_empty() || path.starts_with(b"/") {
        return None;
    }
    let mut used = base.iter().rposition(|b| *b == b'/').unwrap_or(0);
    out.get_mut(..used)?.copy_from_slice(&base[..used]);
    while !path.is_empty() {
        let saved = used;
        if used != 0 {
            *out.get_mut(used)? = b'/';
            used += 1;
        }
        let start = used;
        while let Some((&byte, tail)) = path.split_first() {
            path = tail;
            if byte == b'/' {
                break;
            }
            let byte = if byte == b'%' {
                let digits = core::str::from_utf8(tail.get(..2)?).ok()?;
                if !digits.as_bytes().iter().all(u8::is_ascii_hexdigit) {
                    return None;
                }
                path = &tail[2..];
                u8::from_str_radix(digits, 16).ok()?
            } else {
                byte
            };
            if matches!(byte, b'/' | b'\\' | b':') || byte.is_ascii_control() {
                return None;
            }
            *out.get_mut(used)? = byte;
            used += 1;
        }
        match &out[start..used] {
            b"" | b"." => used = saved,
            b".." if saved == 0 => return None,
            b".." => used = out[..saved].iter().rposition(|b| *b == b'/').unwrap_or(0),
            _ => {}
        }
    }
    core::str::from_utf8(&out[..used]).ok()?;
    (used != 0 && used <= PATH).then_some(used)
}

#[derive(Clone, Copy)]
struct Entry {
    id: u16,
    path: u16,
    offset: u32,
}

// Compact exact names. Comparing the bytes avoids trusting a hash of a
// user-provided path or guessing the chapter from its position in the ZIP.
struct Manifest {
    data: [u8; 17 * 1024],
    items: [Entry; LIMIT],
    spine: [u16; LIMIT],
    count: usize,
    positions: usize,
    used: usize,
}

impl Manifest {
    const fn new() -> Self {
        Self {
            data: [0; 17 * 1024],
            items: [Entry {
                id: 0,
                path: 0,
                offset: 0,
            }; LIMIT],
            spine: [0; LIMIT],
            count: 0,
            positions: 0,
            used: 0,
        }
    }
    fn path(&self, n: usize) -> &[u8] {
        let end = if n + 1 == self.count {
            self.used
        } else {
            self.items[n + 1].id as usize
        };
        &self.data[self.items[n].path as usize..end]
    }
    fn lookup(&self, ids: &[u32], id: &[u8]) -> Result<usize, usize> {
        ids[..self.count].binary_search_by(|&index| {
            let item = self.items[index as usize];
            self.data[item.id as usize..item.path as usize].cmp(id)
        })
    }
    fn add(&mut self, base: &[u8], tag: &[u8], ids: &mut [u32]) -> Option<()> {
        let href = attr(tag, b"href")?;
        let kind = attr(tag, b"media-type").unwrap_or_default().trim_ascii();
        if !matches!(
            kind,
            b"application/xhtml+xml" | b"text/html" | b"application/xml"
        ) && !(kind.is_empty()
            && [b"html".as_slice(), b"htm"]
                .iter()
                .any(|s| href.ends_with(s)))
        {
            return Some(());
        }
        let id = self.used;
        let path = id + unescape(attr(tag, b"id")?, &mut self.data[id..])?;
        let insertion = self.lookup(ids, &self.data[id..path]).err()?;
        self.used = path + resolve(base, href, &mut self.data[path..])?;
        *self.items.get_mut(self.count)? = Entry {
            id: id as u16,
            path: path as u16,
            offset: 0,
        };
        ids.copy_within(insertion..self.count, insertion + 1);
        ids[insertion] = self.count as u32;
        self.count += 1;
        Some(())
    }
    fn refer(&mut self, tag: &[u8], ids: &[u32]) -> Option<()> {
        let mut id = [0; PATH];
        let n = unescape(attr(tag, b"idref")?, &mut id)?;
        // Non-text spine entries (e.g. an SVG cover) have no text page.
        if let Ok(item) = self.lookup(ids, &id[..n]) {
            *self.spine.get_mut(self.positions)? = ids[item] as u16;
            self.positions += 1;
        }
        Some(())
    }
    fn locate(&mut self, paths: &[u32], name: &str, member: Member) -> Option<()> {
        let first = paths.partition_point(|&n| self.path(n as usize) < name.as_bytes());
        for &n in &paths[first..] {
            if self.path(n as usize) != name.as_bytes() {
                break;
            }
            let item = &mut self.items[n as usize];
            if item.offset != 0 {
                return None;
            }
            item.offset = member.offset;
        }
        Some(())
    }
}

struct Scratch {
    xml: Xml<2048>,
    manifest: Manifest,
    package: [u8; PATH],
}
const _: () = assert!(size_of::<Scratch>() <= 28 * 1024);
const _: () = assert!(size_of::<Index>() <= 4096);

impl Scratch {
    const fn new() -> Self {
        Self {
            xml: Xml::new(),
            manifest: Manifest::new(),
            package: [0; PATH],
        }
    }
    fn parse(&mut self, source: &mut File) -> Option<Index> {
        let mut zip = Archive::new(source)?;
        let container = zip.find("META-INF/container.xml")?;
        if container.size > 128 * 1024 {
            return None;
        }
        let mut size = 0;
        let Self {
            xml,
            manifest,
            package,
        } = self;
        metadata(&mut zip, container, xml, |tag| {
            if size == 0
                && local_name(tag) == b"rootfile"
                && matches!(
                    attr(tag, b"media-type"),
                    None | Some(b"application/oebps-package+xml")
                )
            {
                size = resolve(&[], attr(tag, b"full-path")?, package)?;
            }
            Some(())
        })?;
        let base = &package[..size];
        let opf = zip.find(core::str::from_utf8(base).ok()?)?;
        if opf.size > 2 * 1024 * 1024 {
            return None;
        }
        manifest.count = 0;
        manifest.positions = 0;
        manifest.used = 0;
        // Reuse the output array as two temporary exact-name indexes. Item
        // numbers are independent of both spine order and ZIP member order.
        let mut offsets = [0u32; LIMIT];
        let mut section = 0;
        metadata(&mut zip, opf, xml, |tag| {
            let closing = tag.starts_with(b"/");
            match local_name(tag.strip_prefix(b"/").unwrap_or(tag)) {
                b"manifest" => section = if closing { 0 } else { 1 },
                b"spine" => section = if closing { 0 } else { 2 },
                b"item" if !closing && section == 1 => manifest.add(base, tag, &mut offsets)?,
                b"itemref" if !closing && section == 2 => manifest.refer(tag, &offsets)?,
                _ => {}
            }
            Some(())
        })?;
        if manifest.positions == 0 {
            return None;
        }
        let paths = &mut offsets[..manifest.count];
        paths.sort_unstable_by_key(|&n| manifest.path(n as usize));
        zip.for_each(|name, member| manifest.locate(paths, name, member))?;
        for (pos, &item) in manifest.spine[..manifest.positions].iter().enumerate() {
            let offset = manifest.items[usize::from(item)].offset;
            if offset == 0 {
                return None;
            }
            offsets[pos] = offset;
        }
        Some(Index {
            offsets,
            count: manifest.positions as u16,
        })
    }
}

fn metadata(
    zip: &mut Archive<'_>,
    member: Member,
    xml: &mut Xml<2048>,
    mut tag: impl FnMut(&[u8]) -> Option<()>,
) -> Option<()> {
    *xml = Xml::new();
    zip.stream(member, |data| {
        for &byte in data {
            if let Some(Event::Markup(bytes, _)) = xml.feed(byte) {
                tag(bytes)?;
            }
        }
        Some(())
    })?;
    xml.complete().then_some(())
}

pub(super) fn open(source: &mut File) -> Option<Index> {
    #[cfg(not(target_os = "none"))]
    {
        Scratch::new().parse(source)
    }
    #[cfg(target_os = "none")]
    {
        // SAFETY: app_main serializes the firmware ABI. Reject a reentrant
        // borrow, and keep the metadata tables off the reader task stack.
        static mut WORK: Scratch = Scratch::new();
        static mut BUSY: bool = false;
        unsafe {
            if BUSY {
                return None;
            }
            BUSY = true;
            let result = (&mut *core::ptr::addr_of_mut!(WORK)).parse(source);
            BUSY = false;
            result
        }
    }
}

#[cfg(test)]
#[path = "epub_tests.rs"]
mod tests;

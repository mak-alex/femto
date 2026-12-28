//! The archive reader against archives written here byte by byte, so that
//! they can say what no archiver would write.
use std::io::Cursor;

use epub_stream::zip::StreamingZip;

/// One file of an archive, as the archive's headers describe it.
struct Entry<'a> {
    name: &'a str,
    /// 0 for stored, 8 for DEFLATE.
    method: u16,
    packed: Vec<u8>,
    /// The size the headers state for the file once unpacked.
    size: usize,
}

fn stored<'a>(name: &'a str, data: &[u8]) -> Entry<'a> {
    Entry {
        name,
        method: 0,
        packed: data.to_vec(),
        size: data.len(),
    }
}

/// An archive without checksums: zero is how a writer says it computed none.
fn archive(entries: &[Entry]) -> Vec<u8> {
    let (mut bytes, mut directory) = (Vec::new(), Vec::new());
    for entry in entries {
        // The fields a local header and a directory record share.
        let mut fields = Vec::new();
        fields.extend(20u16.to_le_bytes());
        fields.extend(0x0800u16.to_le_bytes());
        fields.extend(entry.method.to_le_bytes());
        fields.extend([0; 8]);
        fields.extend((entry.packed.len() as u32).to_le_bytes());
        fields.extend((entry.size as u32).to_le_bytes());
        fields.extend((entry.name.len() as u16).to_le_bytes());
        let local = bytes.len() as u32;
        bytes.extend(b"PK\x03\x04");
        bytes.extend(&fields);
        bytes.extend([0; 2]);
        bytes.extend(entry.name.bytes());
        bytes.extend(&entry.packed);
        directory.extend(b"PK\x01\x02");
        directory.extend(20u16.to_le_bytes());
        directory.extend(&fields);
        directory.extend([0; 12]);
        directory.extend(local.to_le_bytes());
        directory.extend(entry.name.bytes());
    }
    let start = bytes.len() as u32;
    bytes.extend(&directory);
    bytes.extend(b"PK\x05\x06");
    bytes.extend([0; 4]);
    bytes.extend((entries.len() as u16).to_le_bytes());
    bytes.extend((entries.len() as u16).to_le_bytes());
    bytes.extend((directory.len() as u32).to_le_bytes());
    bytes.extend(start.to_le_bytes());
    bytes.extend([0; 2]);
    bytes
}

fn open(entries: &[Entry]) -> StreamingZip<Cursor<Vec<u8>>> {
    StreamingZip::new(Cursor::new(archive(entries))).unwrap()
}

/// DEFLATE of a run of zero bytes with the fixed code (RFC 1951, section
/// 3.2.6): one literal, then matches of 258 bytes at distance one, which
/// take 13 bits each.
fn deflated_zeros(len: usize) -> Vec<u8> {
    assert_eq!(len % 258, 1);
    // A final block of the fixed code, then the literal 0.
    let mut bits = vec![1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0];
    for _ in 0..len / 258 {
        // Length code 285 and distance code 0.
        bits.extend([1, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0]);
    }
    // The end of the block.
    bits.extend([0; 7]);
    bits.chunks(8)
        .map(|byte| byte.iter().rev().fold(0, |byte, bit| byte << 1 | bit))
        .collect()
}

fn zeros(name: &str, len: usize, stated: usize) -> Entry<'_> {
    Entry {
        name,
        method: 8,
        packed: deflated_zeros(len),
        size: stated,
    }
}

/// An entry is as large as the archive's directory states, which is the
/// size every limit is checked against. One that unpacks to more is refused
/// before more than that is written, and one that unpacks to less is refused
/// too, by both ways of reading.
#[test]
fn an_entry_that_is_not_the_size_it_states_is_refused() {
    const LARGE: usize = 1 + 258 * 4096;
    let entries = [
        zeros("true", LARGE, LARGE),
        zeros("more", LARGE, 16),
        zeros("one more", 259, 258),
        zeros("less", 259, 260),
        zeros("none", 1, 0),
        Entry {
            size: 4,
            ..stored("stored more", b"sixteen bytes...")
        },
        Entry {
            size: 16,
            ..stored("stored less", b"four")
        },
    ];
    assert!(entries[1].packed.len() < 8 * 1024);
    let mut zip = open(&entries);
    for entry in &entries {
        let listed = zip.get_entry(entry.name).unwrap().clone();
        let mut written = Vec::new();
        let streamed = zip.read_file_to_writer(&listed, &mut written);
        assert!(
            written.len() <= entry.size,
            "{}: {} bytes written of an entry that states {}",
            entry.name,
            written.len(),
            entry.size
        );
        // Room to spare, so that only the stated size can be what stops it.
        let mut buffer = vec![0xaa; entry.size + 1024];
        let read = zip.read_file(&listed, &mut buffer);
        if entry.name == "true" {
            assert_eq!(streamed, Ok(LARGE));
            assert_eq!(read, Ok(LARGE));
            assert_eq!(written, vec![0; LARGE]);
            assert_eq!(&buffer[..LARGE], &written[..]);
        } else {
            assert!(streamed.is_err(), "{}: {streamed:?}", entry.name);
            assert!(read.is_err(), "{}: {read:?}", entry.name);
            assert!(
                buffer[entry.size..].iter().all(|byte| *byte == 0xaa),
                "{}: read past the size it states",
                entry.name
            );
        }
    }
}

/// `Document::resource` reads with a cap of `image::MAX_ENCODED_BYTES`. A
/// book of a few kilobytes cannot make it return more by understating what
/// an entry unpacks to.
#[test]
fn a_resource_is_never_larger_than_the_cap() {
    const CAP: usize = folioink_reader::image::MAX_ENCODED_BYTES;
    let book = |image: Entry| {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("book.epub");
        let bytes = archive(&[
            stored("mimetype", b"application/epub+zip"),
            stored(
                "META-INF/container.xml",
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            ),
            stored(
                "OEBPS/content.opf",
                br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:x</dc:identifier><dc:title>Book</dc:title><dc:language>en</dc:language></metadata><manifest><item id="c" href="c.xhtml" media-type="application/xhtml+xml"/><item id="i" href="big.png" media-type="image/png"/></manifest><spine><itemref idref="c"/></spine></package>"#,
            ),
            stored(
                "OEBPS/c.xhtml",
                br#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>c</title></head><body><p>Text.</p></body></html>"#,
            ),
            image,
        ]);
        assert!(bytes.len() < 64 * 1024, "the book is {} bytes", bytes.len());
        std::fs::write(&path, bytes).unwrap();
        folioink_reader::document::Document::open(&path).unwrap()
    };
    const LARGE: usize = 1 + 258 * (4 * CAP / 258);
    assert!(
        book(zeros("OEBPS/big.png", LARGE, 16))
            .resource("big.png")
            .is_err()
    );
    // An entry within the cap that is the size it states is read.
    const SMALL: usize = 1 + 258 * 4096;
    assert_eq!(
        book(zeros("OEBPS/big.png", SMALL, SMALL))
            .resource("big.png")
            .unwrap(),
        vec![0; SMALL]
    );
}

/// Names that differ only in case are different files (EPUB OCF 3.3,
/// section 4.2.2), and so are a name and the same name after a slash.
#[test]
fn a_name_finds_the_entry_of_exactly_that_name() {
    let entries = [
        stored("OEBPS/Chapter.xhtml", b"upper"),
        stored("OEBPS/chapter.xhtml", b"lower"),
        stored("/a", b"rooted"),
        stored("a", b"relative"),
        stored("mimetype", b"application/epub+zip"),
    ];
    let mut zip = open(&entries);
    for entry in &entries {
        let found = zip.get_entry(entry.name).unwrap().clone();
        assert_eq!(found.filename, entry.name);
        let mut read = Vec::new();
        zip.read_file_to_writer(&found, &mut read).unwrap();
        assert_eq!(read, entry.packed, "{}", entry.name);
    }
    // A name no entry has exactly still finds one that differs in case or
    // by a leading slash: the first such in the archive.
    for (name, found) in [
        ("oebps/CHAPTER.xhtml", "OEBPS/Chapter.xhtml"),
        ("/A", "/a"),
        ("A", "/a"),
        ("/mimetype", "mimetype"),
        ("MIMETYPE", "mimetype"),
    ] {
        assert_eq!(zip.get_entry(name).unwrap().filename, found, "{name}");
    }
    assert!(zip.get_entry("b").is_none());
}

/// DEFLATE without compression (RFC 1951, section 3.2.4): a block for each
/// part, the last of them marked final.
fn deflated(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        out.push(u8::from(index + 1 == parts.len()));
        out.extend((part.len() as u16).to_le_bytes());
        out.extend((!(part.len() as u16)).to_le_bytes());
        out.extend(*part);
    }
    out
}

/// A buffer of exactly the size an entry states is large enough, also when
/// the stream has bytes left once the buffer is full: an empty file written
/// with DEFLATE, as Python's `zipfile` writes it, is nothing but its end
/// marker, and an end marker may fall in the read after the last data.
#[test]
fn an_entry_reads_into_a_buffer_of_exactly_its_size() {
    let text: Vec<u8> = (0..8187).map(|i| b'a' + (i % 26) as u8).collect();
    // The reader takes the archive 8 KiB at a time. The first block and its
    // five-byte header fill one read, and the empty final block is the next.
    let entries = [
        stored("stored", b"as it is"),
        Entry {
            name: "empty",
            method: 8,
            packed: deflated(&[b""]),
            size: 0,
        },
        Entry {
            name: "one read",
            method: 8,
            packed: deflated(&[b"in one block"]),
            size: 12,
        },
        Entry {
            name: "two reads",
            method: 8,
            packed: deflated(&[&text, b""]),
            size: text.len(),
        },
    ];
    let expected: [&[u8]; 4] = [b"as it is", b"", b"in one block", &text];
    let mut zip = open(&entries);
    let mut refused = Vec::new();
    for (entry, expected) in entries.iter().zip(expected) {
        let listed = zip.get_entry(entry.name).unwrap().clone();
        let mut buffer = vec![0xaa; expected.len()];
        match zip.read_file(&listed, &mut buffer) {
            Ok(count) => assert_eq!(&buffer[..count], expected, "{}", entry.name),
            Err(error) => refused.push((entry.name, error)),
        }
    }
    assert!(refused.is_empty(), "{refused:?}");
}

/// An entry that holds more than it states is refused and not cut short.
#[test]
fn an_entry_larger_than_the_buffer_it_asked_for_is_refused() {
    let mut zip = open(&[Entry {
        name: "more",
        method: 8,
        packed: deflated(&[b"more than four bytes"]),
        size: 4,
    }]);
    let listed = zip.get_entry("more").unwrap().clone();
    assert!(zip.read_file(&listed, &mut [0; 4]).is_err());
}

#[cfg(not(target_os = "espidf"))]
#[test]
fn desktop_reads_a_single_large_xhtml_novel_but_keeps_the_archive_cap() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("novel.epub");
    let sample = include_bytes!("../../../tests/fixtures/sample.epub");
    let mut zip = StreamingZip::new(Cursor::new(sample.as_slice())).unwrap();
    let mut entries: Vec<_> = zip.entries().cloned().collect();
    entries.sort_by_key(|entry| entry.local_header_offset);
    for (size, readable) in [(1_350_000, true), (2_100_000, false)] {
        let items:Vec<_>=entries.iter().map(|entry|{
            if entry.filename=="EPUB/one.xhtml" {
                let xml=format!("<html xmlns=\"http://www.w3.org/1999/xhtml\"><body>{}<p>Конец</p></body></html>",format!("<p>{}</p>","я".repeat(250)).repeat(size/506));
                stored(&entry.filename,xml.as_bytes())
            } else {
                let mut buf=vec![0;entry.uncompressed_size as usize];
                zip.read_file(entry,&mut buf).unwrap();
                stored(&entry.filename,&buf)
            }
        }).collect();
        std::fs::write(&file, archive(&items)).unwrap();
        let mut book = folioink_reader::document::Document::open(&file).unwrap();
        let result = book.chapter(0);
        if readable {
            let chapter = result.unwrap();
            assert!(
                matches!(chapter.blocks.last(),Some(folioink_reader::document::Block::Text(p)) if p.text=="Конец")
            );
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn selecting_the_active_omnibus_in_recent_keeps_its_worker_unless_the_file_changed() {
    use folioink_reader::{
        controller::Reader,
        document::Document,
        layout::{Font, Fonts},
        state::Library,
        ui::ReaderUi,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("omnibus.fb2.zip");
    let write = |letter: char| {
        let section = format!(
            "<section><p>{}</p></section>",
            letter.to_string().repeat(16_000)
        );
        let xml = format!(
            "<FictionBook><body>{}</body></FictionBook>",
            section.repeat(70)
        );
        let crc = crc32fast::hash(xml.as_bytes()).to_le_bytes();
        let mut bytes = archive(&[stored("a.fb2", xml.as_bytes())]);
        bytes[14..18].copy_from_slice(&crc);
        let central = 30 + "a.fb2".len() + xml.len();
        bytes[central + 16..central + 20].copy_from_slice(&crc);
        std::fs::write(&path, bytes).unwrap();
    };
    write('a');
    let library = Library::scan_cached(dir.path(), 32).unwrap();
    assert_eq!(library.entries.len(), 1, "{:?}", library.errors);
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().into(), 32).unwrap();
    ui.set_library(library);
    let mut reader = Reader::new(
        Document::from_text("start", "sample").unwrap(),
        Fonts::new(
            Font::from_bytes(include_bytes!("../../../tests/fixtures/DejaVuSerif.ttf").to_vec())
                .unwrap(),
        ),
        Default::default(),
    )
    .unwrap();
    ui.open_library();
    ui.select(&mut reader).unwrap();
    ui.select(&mut reader).unwrap();
    while ui.is_opening() {
        ui.poll_open(&mut reader);
    }
    assert!(reader.document.indexing_book());
    ui.turn(&mut reader, true).unwrap();
    reader.record_position(10);
    let position = reader.position();
    let id = reader.document.metadata.id.clone();
    let recent = |ui: &mut ReaderUi, reader: &mut Reader| {
        ui.open_library();
        ui.turn(reader, true).unwrap();
        ui.select(reader).unwrap();
        ui.select(reader).unwrap();
    };
    recent(&mut ui, &mut reader);
    assert!(!ui.is_opening() && !ui.is_open());
    assert!(reader.document.indexing_book());
    assert_eq!(reader.position(), position);

    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while reader.document.indexing_book() {
        reader.poll_book_index().unwrap();
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    recent(&mut ui, &mut reader);
    assert!(!ui.is_opening() && !ui.is_open());
    assert!(!reader.document.indexing_book());
    assert_eq!(reader.position(), position);

    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::remove_file(&path).unwrap();
    recent(&mut ui, &mut reader);
    assert!(ui.is_open() && !ui.is_opening());
    write('b');
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    recent(&mut ui, &mut reader);
    assert!(ui.is_opening());
    while ui.is_opening() {
        ui.poll_open(&mut reader);
    }
    assert_ne!(reader.document.metadata.id, id);
}

#[test]
fn fb2_zip_and_xml_share_note_ranges_with_utf8_markers() {
    use folioink_reader::document::Document;
    let fb2 = r##"<FictionBook xmlns:l="http://www.w3.org/1999/xlink">
    <body><section><p>Текст <a l:href="#п1" type="note"><sup>[1]</sup></a> и <a l:href="#п2">2</a></p></section></body>
    <body name="Комментарии"><section><p id="п1">Первое.</p><p>Продолжение.</p><p id="п2">Второе.</p></section></body>
    </FictionBook>"##;
    let dir = tempfile::tempdir().unwrap();
    let zip = archive(&[stored("book.fb2", fb2.as_bytes())]);
    for (name, bytes) in [("book.fb2", fb2.as_bytes()), ("book.fb2.zip", &zip)] {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        let mut doc = Document::open(&path).unwrap();
        let src = doc.chapter(0).unwrap();
        assert_eq!(src.links.len(), 2);
        assert_eq!(src.links[0].label, "[1]");
        for (link, expected) in src.links.iter().zip([(0, 2), (2, 3)]) {
            assert!(link.noteref);
            let (note, pos) = doc.resolve_note(&src.href, &link.href).unwrap();
            assert_eq!(pos, note.notes[0].start);
            assert_eq!((pos.block, note.notes[0].end.block), expected);
        }
    }
}

#[test]
fn epub_legacy_numbers_need_local_note_anchors() {
    use folioink_reader::document::Document;
    let zip=archive(&[
        stored("mimetype",b"application/epub+zip"),
        stored("META-INF/container.xml",br#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#),
        stored("book.opf",br#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Test</dc:title></metadata><manifest><item id="src" media-type="application/xhtml+xml" href="one.xhtml"/><item id="dest" media-type="application/xhtml+xml" href="two.xhtml"/></manifest><spine><itemref idref="src"/></spine></package>"#),
        stored("one.xhtml",br#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Book<a href="two.xhtml#_ftn1"><sup>[1]</sup></a><a href="two.xhtml#_ftn2">chapter</a><a href="https://example.org/#fn1">1</a><a href="two.xhtml#ch2">2</a></p></body></html>"#),
        stored("two.xhtml",br#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p id="_ftn1">Note</p><p>Text</p><p id="_ftn2">Next</p></body></html>"#),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.epub");
    std::fs::write(&path, zip).unwrap();
    let mut doc = Document::open(path).unwrap();
    let src = doc.chapter(0).unwrap();
    assert_eq!(
        src.links.iter().map(|l| l.noteref).collect::<Vec<_>>(),
        [true, false, false, false]
    );
    let (note, pos) = doc.resolve_note(&src.href, &src.links[0].href).unwrap();
    assert_eq!(note.notes[0].start, pos);
    assert_eq!(note.notes[0].end.block, 2);
    assert!(
        doc.resolve_note(&src.href, "https://example.org/#fn1")
            .is_err()
    );
    assert!(doc.resolve_note(&src.href, "two.xhtml#missing").is_err());
}

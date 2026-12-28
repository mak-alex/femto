use super::super::archive::{file, fixture};
use super::*;

const CONTAINER: &[u8] = br#"<?xml version="1.0"?><container><rootfiles>
<ocf:rootfile full-path = 'OEBPS/Book/package.opf' media-type='application/oebps-package+xml'/>
</rootfiles></container>"#;
const OPF: &[u8] = br#"<opf:package><opf:manifest>
<item media-type="application/xhtml+xml" href="../text/a%20b.xhtml#ref" id="a"/>
<item id="b" href="./b&amp;c.xhtml" media-type="application/xhtml+xml"/>
<item id="x" href="missing.css" media-type="text/css"/>
</opf:manifest><opf:spine><opf:itemref idref="b" /><itemref idref="a"/><itemref idref="b"/></opf:spine></opf:package>"#;

fn book(opf: &[u8], first: &[u8], second: &[u8]) -> File {
    file(&fixture(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/Book/package.opf", opf),
        ("OEBPS/text/a b.xhtml", second),
        ("OEBPS/Book/b&c.xhtml", first),
    ]))
}

fn read(index: &Index, file: &mut File, position: u16) -> Option<String> {
    let mut chapter = index.reader(file, position)?;
    let mut text = String::new();
    while chapter.next(file, |data| {
        text.push_str(std::str::from_utf8(data).ok()?);
        Some(())
    })? {}
    Some(text)
}

#[test]
fn spine_orders_and_repeats_paths_without_flattening_the_archive() {
    let mut file=book(OPF, "<html><head><title>skip</title></head><body><h2>Қазақ</h2><p>Сл<em>о</em>во&nbsp;&amp;&#32;ә!</p></body></html>".as_bytes(), b"<x:body><p>Last</p></x:body>");
    let index = open(&mut file).unwrap();
    assert_eq!(index.len(), 3);
    assert!(size_of::<Chapter>() < 384);
    assert_eq!(read(&index, &mut file, 1).as_deref(), Some("Last"));
    for i in [0, 2] {
        assert_eq!(
            read(&index, &mut file, i).as_deref(),
            Some("Қазақ\n\nСлово & ә!")
        );
    }
    assert!(index.reader(&mut file, 3).is_none());
}

#[test]
fn long_spine_with_shared_targets_and_unrelated_archive_order() {
    // Every id except the first is inserted ahead of existing entries.
    // Targets repeat in the manifest. Duplicating them in the ZIP is invalid.
    let mut opf = String::from("<package><manifest>");
    for i in (0..LIMIT).rev() {
        let href = if i % 2 == 0 { "b" } else { "a" };
        opf.push_str(&format!(
            r#"<item id="i{i:03}" href="{href}" media-type="application/xhtml+xml"/>"#
        ));
    }
    opf.push_str("</manifest><spine>");
    for i in 0..LIMIT {
        opf.push_str(&format!(r#"<itemref idref="i{i:03}"/>"#));
    }
    opf.push_str("</spine></package>");
    let mut entries = vec![
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/Book/package.opf", opf.as_bytes()),
        ("OEBPS/Book/a", b"<body>odd</body>"),
        ("OEBPS/Book/b", b"<body>even</body>"),
    ];
    let mut source = file(&fixture(&entries));
    let index = open(&mut source).unwrap();
    assert_eq!(usize::from(index.len()), LIMIT);
    for pos in [0, 1, 333, 766, 767] {
        let expected = if pos % 2 == 0 { "even" } else { "odd" };
        assert_eq!(read(&index, &mut source, pos).as_deref(), Some(expected));
    }
    entries.push(("OEBPS/Book/a", b"<body>duplicate</body>"));
    assert!(open(&mut file(&fixture(&entries))).is_none());
}

#[test]
fn arbitrary_chunk_boundaries_do_not_split_scalars_or_leak_markup() {
    let source = r#"<!DOCTYPE html [<!ENTITY bad SYSTEM "file:///no">]>
    <body><P class='a > b'>Алма<!-- > -->ты&#x2014;Қала</p>
    <script>hidden</script><svg><text>hidden</text></svg><style>skip</style>
    <p>1<br/>2 &laquo;сөз&raquo; <![CDATA[>> &]]></p></body>"#;
    for chunk in [1, 2, 3, 7, 23, 4096] {
        let mut body = Body::new();
        let mut text = String::new();
        for part in source.as_bytes().chunks(chunk) {
            body.push(part, |data| {
                text.push_str(std::str::from_utf8(data).unwrap());
                Some(())
            })
            .unwrap();
        }
        assert!(body.complete());
        assert_eq!(text, "Алматы—Қала\n1\n2 «сөз» >> &");
    }
}

#[test]
fn first_screen_is_bounded_and_bad_later_chapters_are_lazy() {
    let first = format!("<body><p>{}</p></body>", "Үлгі ".repeat(40_000));
    let mut file = book(OPF, first.as_bytes(), b"<body>\xFF</body>");
    let index = open(&mut file).unwrap();
    {
        let mut chapter = index.reader(&mut file, 0).unwrap();
        let mut n = 0;
        assert!(
            chapter
                .next(&mut file, |data| {
                    n += data.len();
                    Some(())
                })
                .unwrap()
        );
        assert!((1000..=4096).contains(&n));
        assert_eq!(chapter.next(&mut file, |_| None), None);
    }
    assert!(read(&index, &mut file, 1).is_none());
    assert_eq!(
        read(&index, &mut file, 2).unwrap(),
        "Үлгі ".repeat(40_000).trim_end()
    );
}

#[test]
fn reject_unsafe_paths_invalid_metadata_and_truncated_text() {
    for href in [
        "/a",
        "../../../a",
        "%2e%2e/../../a",
        "a%2f",
        "a%00",
        "https://x",
        "a\\b",
        "%2q",
    ] {
        assert!(resolve(b"pkg/book.opf", href.as_bytes(), &mut [0; 511]).is_none());
    }
    let malformed = String::from_utf8(OPF.to_vec())
        .unwrap()
        .replace("id=\"b\"", "id=\"a\"");
    assert!(open(&mut book(malformed.as_bytes(), b"", b"")).is_none());
    assert!(open(&mut book(b"<manifest/>", b"", b"")).is_none());
    let mut source = book(OPF, b"<body><img/></body>", b"<body>truncated");
    let index = open(&mut source).unwrap();
    assert_eq!(read(&index, &mut source, 0).as_deref(), Some(""));
    assert!(read(&index, &mut source, 1).is_none());
}

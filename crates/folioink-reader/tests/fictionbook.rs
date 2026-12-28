use folioink_reader::{
    document::{Block, Document},
    state::Library,
};
use std::fs;

const BOOK: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns:l="http://www.w3.org/1999/xlink"><description>
<title-info><author><first-name>Анна</first-name><last-name>Орлова</last-name></author>
<book-title>Ёлка &amp; снег</book-title><lang>ru-RU</lang><coverpage><image l:href="#cover"/></coverpage></title-info>
<document-info><author><nickname>Редактор</nickname></author></document-info></description>
<body><section id="intro"><title><p>Начало</p></title><p>У <emphasis>ёлки</emphasis> <strong>снег</strong>&#33;<a type="note" l:href="#n">[1]</a></p>
<section><title><p>Дальше</p></title><p><![CDATA[А < Б]]></p></section></section></body>
<body name="notes"><section id="n"><title><p>1</p></title><p>Примечание</p></section></body>
<binary id="cover" content-type="image/png">YWJj
ZA==</binary></FictionBook>"##;

#[test]
fn fb2_library_tags_keep_nested_series_genres_and_distinct_coauthors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("collection.fb2");
    let tags = r#"
        <genre>sf_fantasy</genre><genre> Общий, Приключения </genre><genre>sf_fantasy</genre>
        <author><nickname>Рысь, старшая</nickname></author>
        <sequence name=" Вода &amp;  лёд " number="2.5"><sequence name="Книга вторая"/></sequence>
        <sequence name="Книга вторая" number="1"/>
        <sequence name="Книга вторая" number="1"/>
        <translator><nickname>Редактор</nickname></translator>
    "#;
    fs::write(
        &path,
        BOOK.replace("</title-info>", &format!("{tags}</title-info>")),
    )
    .unwrap();
    let doc = Document::open(&path).unwrap();
    let metadata = serde_json::to_value(&doc.metadata).unwrap();
    assert_eq!(doc.metadata.author, "Анна Орлова, Рысь, старшая");
    assert_eq!(
        metadata["tags"],
        serde_json::json!({
            "authors":["Анна Орлова", "Рысь, старшая"],
            "series":[{"name":"Вода & лёд", "number":"2.5"}, {"name":"Книга вторая", "number":"1"}],
            "genres":["sf_fantasy","Общий","Приключения"]
        })
    );
}

#[test]
fn numbered_filename_only_fills_missing_title_and_authors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join("01.15.Анна Орлова, Пётр Ёлкин- Северо-запад-2000.fb2");
    let missing = r#"<FictionBook><description><title-info><author><first-name/></author>
        <book-title/><lang>ru</lang></title-info></description><body><p>Снег</p></body></FictionBook>"#;
    fs::write(&path, missing).unwrap();
    let metadata = Document::open(&path).unwrap().metadata;
    assert_eq!(metadata.title, "Северо-запад");
    assert_eq!(metadata.author, "Анна Орлова, Пётр Ёлкин");
    assert_eq!(metadata.tags.authors, ["Анна Орлова", "Пётр Ёлкин"]);
    assert!(metadata.tags.series.is_empty());
    fs::write(&path, BOOK).unwrap();
    let explicit = Document::open(&path).unwrap().metadata;
    assert_eq!(explicit.title, "Ёлка & снег");
    assert_eq!(explicit.author, "Анна Орлова");
    assert!(explicit.tags.authors.is_empty());
    for stem in [
        "Анна Орлова-Без номера-1985",
        "01.Часть 2-Зима-1985",
        "01.Анна Орлова-Без года",
        "01.Анна Орлова-Ошибочный год-123",
        "01.Зимний вечер-Часть первая-2000",
        "01.Анна Орлова--2000",
    ] {
        let path = dir.path().join(format!("{stem}.fb2"));
        fs::write(&path, missing).unwrap();
        let metadata = Document::open(&path).unwrap().metadata;
        assert_eq!(metadata.title, stem);
        assert!(metadata.author.is_empty());
    }
}

#[test]
fn nested_contents_styles_notes_and_cover_survive_seeking() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("one.FB2");
    fs::write(&path, format!("\u{feff}{BOOK}")).unwrap();
    let mut doc = Document::open(&path).unwrap();
    assert_eq!(doc.metadata.title, "Ёлка & снег");
    assert_eq!(doc.metadata.author, "Анна Орлова");
    assert_eq!(doc.metadata.language, "ru-RU");
    assert_eq!(
        doc.metadata
            .contents
            .iter()
            .map(|s| (&*s.title, s.depth))
            .collect::<Vec<_>>(),
        [("Начало", 0), ("Дальше", 1)]
    );
    let href = doc.metadata.contents[1].href.clone();
    let second = doc.resolve_link("", &href).unwrap();
    let other = doc.chapter(second.chapter).unwrap();
    assert!(matches!(&other.blocks[1],Block::Text(p) if p.text=="А < Б"));
    let first = doc.chapter(0).unwrap();
    let Block::Text(p) = &first.blocks[1] else {
        panic!()
    };
    assert_eq!(p.text, "У ёлки снег![1]");
    assert!(
        p.spans
            .iter()
            .any(|s| s.style.italic && &p.text[s.range.clone()] == "ёлки")
    );
    assert!(
        p.spans
            .iter()
            .any(|s| s.style.bold && &p.text[s.range.clone()] == "снег")
    );
    let link = &first.links[0];
    assert!(link.noteref);
    let dest = doc.resolve_link(&first.href, &link.href).unwrap();
    assert!(dest.chapter >= doc.metadata.chapters.len());
    let note = doc.chapter(dest.chapter).unwrap();
    assert!(note.notes.iter().any(|n| n.contains(&dest)));
    assert!(matches!(note.blocks.last(),Some(Block::Text(p)) if p.text=="Примечание"));
    assert_eq!(doc.cover().unwrap(), b"abcd");
}

#[test]
fn library_discovers_fb2_and_zip_and_folds_yo() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("one.Fb2"), BOOK).unwrap();
    fs::write(
        dir.path().join("two.FB2.ZIP"),
        include_bytes!("../../../tests/fixtures/russian.fb2.zip"),
    )
    .unwrap();
    fs::write(dir.path().join("other.zip"), b"unrelated").unwrap();
    let lib = Library::scan_cached(dir.path(), 32).unwrap();
    assert!(lib.errors.is_empty(), "{:?}", lib.errors);
    assert_eq!(lib.search("ЕЛКА").len(), 2);
    assert_eq!(lib.search("ёлка").len(), 2);
    let mut doc = Document::open(dir.path().join("two.FB2.ZIP")).unwrap();
    assert!(matches!(&doc.chapter(0).unwrap().blocks[0],Block::Text(p) if p.text=="Сказка"));
}

#[test]
fn long_cyrillic_titles_respect_byte_budgets_without_cutting_characters() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("headings.fb2");
    let section = format!(
        "<section><title><p>1{}</p></title></section>",
        "ё".repeat(1100)
    );
    fs::write(
        &path,
        format!("<FictionBook><body>{section}</body></FictionBook>"),
    )
    .unwrap();
    let doc = Document::open(&path).unwrap();
    assert_eq!(
        doc.metadata.contents[0].title,
        format!("1{}", "ё".repeat(511))
    );
    fs::write(
        &path,
        format!(
            "<FictionBook><body>{}</body></FictionBook>",
            section.repeat(514)
        ),
    )
    .unwrap();
    assert!(matches!(
        Document::open(path),
        Err(folioink_reader::Error::Limit("FB2 contents"))
    ));
}

#[test]
fn rejects_a_partial_zip_directory_before_selecting_a_book() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("partial.fbz");
    let mut zip = include_bytes!("../../../tests/fixtures/russian.fb2.zip").to_vec();
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
    // A truncated directory can hide a second book after the first valid entry.
    zip[end + 8..end + 12].copy_from_slice(&[2, 0, 2, 0]);
    fs::write(&path, zip).unwrap();
    assert!(Document::open(path).is_err());
}

#[test]
fn oversized_section_is_split_between_paragraphs_without_lost_or_duplicate_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("volume.fb2");
    let para = "Большая история. ".repeat(30);
    let xml = format!(
        "<FictionBook><body><section>{}</section></body></FictionBook>",
        format!("<p>{para}</p>").repeat(2500)
    );
    fs::write(&path, xml).unwrap();
    let mut doc = Document::open(&path).unwrap();
    assert_eq!(doc.metadata.language, "ru");
    assert!(doc.metadata.chapters.len() > 2);
    let mut count = 0;
    for i in (0..doc.metadata.chapters.len()).rev() {
        let chapter = doc.chapter(i).unwrap();
        assert!(!chapter.blocks.is_empty());
        for block in chapter.blocks {
            assert!(matches!(block,Block::Text(p) if p.text.trim()==para.trim()));
            count += 1;
        }
    }
    assert_eq!(count, 2500);
}

#[test]
fn refuses_broken_xml_missing_body_and_non_fb2_archives() {
    let dir = tempfile::tempdir().unwrap();
    for xml in [
        "<FictionBook/>",
        "<FictionBook><body><p>Не конец",
        "<html><body><p>Hello</p></body></html>",
    ] {
        let path = dir.path().join("bad.fb2");
        fs::write(&path, xml).unwrap();
        assert!(Document::open(path).is_err());
    }
    let path = dir.path().join("bad.fb2.zip");
    fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/sample.epub"
        ),
        &path,
    )
    .unwrap();
    assert!(Document::open(path).is_err());
}

#[test]
fn direct_titles_and_inline_spacing_match_the_printed_words() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("direct.fb2");
    fs::write(&path, "<FictionBook><body><title>Первая книга</title>
    <section><p>\n   На  <em>самом</em>  деле\tдва&#160;слова.\n  </p></section></body></FictionBook>").unwrap();
    let mut doc = Document::open(path).unwrap();
    let title = doc.chapter(0).unwrap();
    assert!(
        matches!(title.blocks.first(),Some(Block::Text(p)) if p.text=="Первая книга" && p.spans[0].style.bold)
    );
    let chapter = doc.chapter(1).unwrap();
    let Block::Text(p) = &chapter.blocks[0] else {
        panic!()
    };
    assert_eq!(p.text, "На самом деле два\u{a0}слова.");
    assert!(
        p.spans
            .iter()
            .any(|s| s.style.italic && &p.text[s.range.clone()] == "самом")
    );
}

#[test]
fn russian_notes_body_identifies_untyped_references() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.fb2");
    fs::write(
        &path,
        BOOK.replace("name=\"notes\"", "name=\"Примечания\"")
            .replace("type=\"note\"", ""),
    )
    .unwrap();
    let mut doc = Document::open(path).unwrap();
    let chapter = doc.chapter(0).unwrap();
    assert!(chapter.links[0].noteref);
    let dest = doc
        .resolve_link(&chapter.href, &chapter.links[0].href)
        .unwrap();
    assert!(dest.chapter >= doc.metadata.chapters.len());
}

#[test]
fn broken_inline_image_marker_does_not_hide_the_surrounding_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("image.fb2");
    fs::write(&path,"<FictionBook><body><section><p>До <||img_placeholder_1234||>после</p></section></body></FictionBook>").unwrap();
    let mut doc = Document::open(&path).unwrap();
    let chapter = doc.chapter(0).unwrap();
    assert!(matches!(&chapter.blocks[0],Block::Text(p) if p.text=="До после"));
    assert!(!chapter.warnings.is_empty());
    fs::write(
        &path,
        "<FictionBook><body><p><strong>До</p></strong></body></FictionBook>",
    )
    .unwrap();
    assert!(Document::open(path).is_err());
}

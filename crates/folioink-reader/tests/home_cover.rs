use base64::{Engine, engine::general_purpose::STANDARD};
use folioink_reader::{
    controller::Reader,
    document::Document,
    layout::{Font, Fonts},
    state::ReaderState,
};
use std::{fs, path::PathBuf};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn reader(doc: Document) -> Reader {
    Reader::new(
        doc,
        Fonts::new(Font::load(fixture("DejaVuSerif.ttf")).unwrap()),
        ReaderState::default(),
    )
    .unwrap()
}

#[test]
fn thumbnail_has_fixed_memory_budget_and_tracks_book_and_display_changes() {
    let mut reader = reader(Document::open(fixture("cover.epub")).unwrap());
    assert!(reader.home_cover(0, 128, 4).is_none());
    assert!(reader.home_cover(u32::MAX, u32::MAX, 4).is_none());
    assert!(reader.home_cover(480, 800, 4).is_none());
    let picture = reader.home_cover(120, 192, 4).unwrap();
    assert_eq!((picture.size.width, picture.size.height), (120, 90));
    assert_eq!(picture.pixels.len(), 120 * 90);
    assert!(picture.pixels.iter().all(|p| p % 85 == 0));
    assert!(picture.pixels.contains(&85));
    let mono = reader.home_cover(120, 192, 2).unwrap();
    assert!(mono.pixels.iter().all(|&p| matches!(p, 0 | 255)));
    let small = reader.home_cover(80, 100, 2).unwrap();
    assert_eq!((small.size.width, small.size.height), (80, 60));
    reader
        .open_document(Document::from_text("Book", "Text.").unwrap())
        .unwrap();
    assert!(reader.home_cover(80, 100, 2).is_none());
    reader
        .open_document(Document::open(fixture("cover.epub")).unwrap())
        .unwrap();
    assert!(reader.home_cover(80, 100, 2).is_some());
}

#[test]
fn home_redraws_never_reread_the_cover() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.fb2");
    let xml = |data: &str| {
        format!(
            r##"<FictionBook><description><title-info><book-title>Зима</book-title><coverpage><image l:href="#face"/></coverpage></title-info></description><body><section><p>Снег.</p></section></body><binary id="face" content-type="image/png">{data}</binary></FictionBook>"##
        )
    };
    let png = STANDARD.encode(fs::read(fixture("diagram.png")).unwrap());
    let bad = "Y".repeat(png.len());
    fs::write(&file, xml(&png)).unwrap();
    let mut book = reader(Document::open(&file).unwrap());
    let thumbnail = book.home_cover(120, 192, 4).unwrap().pixels.clone();
    fs::write(&file, xml(&bad)).unwrap();
    assert_eq!(thumbnail, book.home_cover(120, 192, 4).unwrap().pixels);
    let mut damaged = reader(Document::open(&file).unwrap());
    assert!(damaged.home_cover(120, 192, 4).is_none());
    fs::write(&file, xml(&png)).unwrap();
    assert!(damaged.home_cover(120, 192, 4).is_none());
}

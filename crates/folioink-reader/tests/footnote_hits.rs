use folioink_reader::{
    controller::{Action, Reader},
    document::Document,
    layout::{Font, Fonts, Locator},
    state::ReaderState,
};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn open(path: impl AsRef<Path>) -> Reader {
    Reader::new(
        Document::open(path).unwrap(),
        Fonts::new(Font::load(fixture("DejaVuSerif.ttf")).unwrap()),
        ReaderState::default(),
    )
    .unwrap()
}

// Coordinates come from rendered glyphs, including the current paragraph
// indentation, pagination and font. Avoid counting characters as cells.
fn tap(reader: &Reader, index: usize) -> (u32, u32) {
    let link = reader.page_links()[index];
    reader
        .page()
        .lines
        .iter()
        .find_map(|line| {
            let glyph = line.glyphs.iter().find(|g| {
                let at = Locator {
                    byte: g.cluster,
                    ..line.start
                };
                g.advance > 0. && link.start <= at && at < link.end
            })?;
            Some(((glyph.x + glyph.advance / 2.) as u32, line.baseline as u32))
        })
        .unwrap()
}

#[test]
fn adjacent_link_exact_hit_beats_generous_note_target() {
    let mut reader = open(fixture("noterefs.epub"));
    let before = serde_json::to_value(&reader.state).unwrap();
    let original = reader.render(4).unwrap();
    for index in [0, 1] {
        let (x, y) = tap(&reader, index);
        let expected = reader.footnote(index).unwrap().unwrap();
        assert_eq!(expected.0, reader.page_links()[index].label);
        assert!(expected.1.starts_with("A supplemental footnote"));
        assert_eq!(reader.footnote_at(x, y).unwrap(), Some(expected));
    }
    let (x, y) = tap(&reader, 2);
    assert_eq!(reader.link_at(x, y), Some(2));
    assert!(reader.footnote_at(x, y).unwrap().is_none());
    for index in [5, 6] {
        let (x, y) = tap(&reader, index);
        assert!(reader.footnote_at(x, y).is_err());
    }
    assert!(reader.footnote_at(u32::MAX, u32::MAX).unwrap().is_none());
    assert_eq!(serde_json::to_value(&reader.state).unwrap(), before);
    assert!(reader.render(4).unwrap() == original);
}

#[test]
fn semantic_note_uses_exact_range_and_utf8_boundaries() {
    let mut reader = open(fixture("semantic-notes.epub"));
    let (_, text) = reader.footnote(0).unwrap().unwrap();
    assert!(text.starts_with("FIRST_NOTE_START"));
    assert!(text.ends_with("FIRST_NOTE_END"));
    assert!(!text.contains("EXCLUDED"));
    let (_, inline) = reader.footnote(1).unwrap().unwrap();
    assert_eq!(inline, "INLINE_NOTE café styled content");
}

#[test]
fn fb2_digit_brackets_adjacent_markers_and_reflow() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("markers.fb2");
    std::fs::write(&file, r##"<FictionBook xmlns:l="http://www.w3.org/1999/xlink">
      <body><section><title><p>Заголовок</p></title>
      <p>Два комментария [<a type="note" l:href="#note1">1</a>][<a type="note" l:href="#note2">2</a>].</p>
      </section></body>
      <body name="notes">
      <section id="note1"><title><p>1</p></title><p>Первый.</p><p>Ещё строка.</p></section>
      <section id="note2"><title><p>2</p></title><p>Второй.</p></section>
      </body></FictionBook>"##).unwrap();
    let mut reader = open(&file);
    for size in [18., 25., 38.] {
        let mut layout = reader.state.layout;
        layout.font_size = size;
        reader.dispatch(Action::Reflow(layout)).unwrap();
        let position = reader.position();
        for (index, expected) in ["Первый.\nЕщё строка.", "Второй."].iter().enumerate()
        {
            let (x, y) = tap(&reader, index);
            let reference = reader.footnote_at(x, y).unwrap().unwrap();
            assert_eq!(reference, ((index + 1).to_string(), expected.to_string()));
            let edge = if index == 0 { x - 14 } else { x + 14 };
            assert!(reader.link_at(edge, y).is_none());
            assert_eq!(reader.footnote_at(edge, y).unwrap(), Some(reference));
            assert!(reader.footnote_at(0, y).unwrap().is_none());
        }
        assert_eq!(reader.position(), position);
    }
}

#[test]
#[ignore = "requires a local book with notes in FOLIOINK_NOTE_BOOK"]
fn local_first_markers() {
    let mut reader = open(std::env::var_os("FOLIOINK_NOTE_BOOK").unwrap());
    for _ in 0..96 {
        if reader.page_links().iter().any(|link| link.noteref) {
            break;
        }
        reader.dispatch(Action::Next).unwrap();
    }
    let position = reader.position();
    let indexes: Vec<_> = reader
        .page_links()
        .iter()
        .enumerate()
        .filter_map(|(i, link)| link.noteref.then_some(i))
        .collect();
    assert!(!indexes.is_empty());
    for index in indexes {
        let (x, y) = tap(&reader, index);
        let now = std::time::Instant::now();
        let (_, body) = reader.footnote_at(x, y).unwrap().unwrap();
        eprintln!(
            "Local marker at ({x}, {y}) → {} UTF-8 bytes in {:?}",
            body.len(),
            now.elapsed()
        );
        assert!(!body.is_empty());
        assert_eq!(reader.position(), position);
    }
}

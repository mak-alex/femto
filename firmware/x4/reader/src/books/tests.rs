use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

struct Card(PathBuf);

impl Card {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "folioink-x4-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join("folioink").join(name)
    }

    fn scan(&self) -> Books {
        let mut books = Books::new();
        books.set_root(self.path("").to_str().unwrap());
        assert!(books.scan());
        books
    }

    fn add(&self, name: &str, bytes: impl AsRef<[u8]>) {
        let dir = self.path("books");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), bytes).unwrap();
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn card_stays_inside_its_own_directory_and_bounds_the_shelf() {
    let card = Card::new();
    fs::write(card.0.join("outside.txt"), "outside").unwrap();
    let mut books = card.scan();
    assert_eq!(books.len(), 0);
    assert!(!books.open(0));
    assert!(!books.save(0, None));
    card.add("Жұлдыз.TxT", "Үлгі");
    card.add("Another.FB2", "");
    card.add("sample.epub", "");
    card.add(".temporary.txt", "");
    fs::create_dir(card.path("books/folder.txt")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(card.0.join("outside.txt"), card.path("books/link.txt")).unwrap();
    assert!(books.scan());
    assert_eq!(books.len(), 2);
    assert_eq!(books.title(0), "Another");
    assert_eq!(books.title(1), "Жұлдыз");
    assert_eq!(books.title(2), "");
    assert_eq!(
        [books.format(0), books.format(1), books.format(2)],
        ["FB2", "TXT", ""]
    );
    assert_ne!(books.file_key(0), books.file_key(1));
    assert_eq!(books.file_key(2), 0);
    assert!(!books.open(0));
    assert!(books.open(1));
    for n in 0..100 {
        card.add(&format!("{n}.txt"), "Example");
    }
    assert!(books.scan());
    assert_eq!(books.len(), MAX_FILES);
    assert_eq!(books.size(), 0);
    assert_eq!(fs::read(card.0.join("outside.txt")).unwrap(), b"outside");
    assert!(size_of::<Books>() < 10 * 1024);
}

#[test]
fn txt_stream_skips_bom_and_supports_random_utf8_byte_ranges() {
    let card = Card::new();
    let text = format!("{}Қала\r\n{}", "a".repeat(1020), "Орбита\n".repeat(120_000));
    card.add("A.txt", format!("\u{feff}{text}"));
    card.add("B.txt", [0xff, 0xfe, b'X', 0]);
    let mut books = card.scan();
    assert!(books.open(0));
    assert_eq!(books.size() as usize, text.len());
    let mut out = [0; 4096];
    for offset in [0, 1020, 1021, 1_000_000, text.len() - 3, text.len(), 0] {
        let n = books.read(offset as u32, &mut out);
        assert_eq!(n, (text.len() - offset).min(out.len()));
        assert_eq!(&out[..n], &text.as_bytes()[offset..offset + n]);
    }
    assert!(!books.open(1));
    assert_eq!(books.read(0, &mut out), 0);
}

#[test]
fn resume_survives_a_torn_write_and_is_specific_to_the_book() {
    let card = Card::new();
    card.add("A.txt", "Chapter 1\nChapter 2\n");
    card.add("B.txt", "Chapter 1\nChapter 2\n");
    let mut books = card.scan();
    assert!(books.open(0));
    assert!(books.save(10, Some(0)));
    assert!(books.save(0, Some(10)));
    assert!(!books.save(books.size(), None));
    assert!(!books.save(1, Some(NONE)));
    let slot = books.slot(2).unwrap();
    assert!(books.open(1));
    assert_eq!(books.saved_position(), 0);
    assert_eq!(books.bookmark(), None);
    assert!(books.save_settings(b"12345678"));
    drop(books);

    let mut books = card.scan();
    let mut settings = [0; 8];
    assert_eq!(books.read_settings(&mut settings), settings.len());
    assert_eq!(&settings, b"12345678");
    assert!(books.open(0));
    assert_eq!(books.bookmark(), Some(10));
    fs::write(slot.as_str(), b"FIP1").unwrap();
    assert!(books.open(0));
    assert_eq!(books.saved_position(), 10);
    assert_eq!(books.bookmark(), Some(0));
    assert!(books.save(10, None));
    assert!(books.open(0));
    assert_eq!(books.bookmark(), None);
    card.add("A.txt", "Chapter 3\nChapter 4\n");
    assert!(books.open(0));
    assert_eq!(books.saved_position(), 0);
}

#[test]
fn unavailable_progress_directory_does_not_prevent_reading_or_closing() {
    let card = Card::new();
    card.add("A.txt", b"still readable");
    fs::write(card.path("progress"), b"leave untouched").unwrap();
    let mut books = card.scan();
    assert!(books.open(0));
    assert!(!books.save(6, Some(0)));
    assert_eq!(books.saved_position(), 0);
    assert_eq!(books.bookmark(), None);
    let mut text = [0; 8];
    assert_eq!(books.read(6, &mut text), 8);
    assert_eq!(&text, b"readable");
    books.close();
    assert_eq!(books.size(), 0);
    assert_eq!(books.read(0, &mut text), 0);
    assert!(!books.save(0, None));
    assert_eq!(fs::read(card.path("progress")).unwrap(), b"leave untouched");
}

#[test]
fn fb2_extracts_utf8_paragraphs_without_metadata_notes_or_binary() {
    let card = Card::new();
    let xml = r##"<?xml version="1.0" encoding="UTF-8"?>
        <f:FictionBook xmlns:f="http://www.gribuser.ru/xml/fictionbook/2.0">
          <description><p>metadata</p></description>
          <!-- <body>ignore this</body> -->
          <f:body><section id=">"><title><p> Кітап </p></title>
            <p>Снег <emphasis>&amp;</emphasis> &#x1F31F; &#33;</p>
            <empty-line/><p>Таңертең &lt;сноска&gt;<a href="#n">[1]</a></p>
          </section></f:body>
          <body name="notes"><p>other body</p></body>
          <binary>ignored</binary>
        </f:FictionBook>"##;
    card.add("A.fb2", xml);
    let mut books = card.scan();
    assert!(books.open(0));
    let expected = "Кітап\nСнег & 🌟 !\n\nТаңертең <сноска>[1]";
    assert_eq!(books.size() as usize, expected.len());
    let mut bytes = [0; 3];
    for start in (0..expected.len()).rev() {
        let n = books.read(start as u32, &mut bytes);
        assert_eq!(n, bytes.len().min(expected.len() - start));
        assert_eq!(&bytes[..n], &expected.as_bytes()[start..start + n]);
    }
}

#[test]
fn long_fb2_can_seek_backwards_across_compacted_index_entries() {
    let card = Card::new();
    let line = "Көктем & снег 🌨";
    let expected = format!("{line}\n").repeat(50_000);
    let xml = "<p>Көктем &amp; снег &#x1f328;</p>".repeat(50_000);
    card.add(
        "Long.fb2",
        format!("<FictionBook><body>{xml}</body></FictionBook>"),
    );
    let mut books = card.scan();
    assert!(books.open(0));
    let expected = expected.trim_end().as_bytes();
    assert_eq!(books.size() as usize, expected.len());
    let mut out = [0; 4096];
    for offset in [1_000_000, 32_767, 0, expected.len() - 9, 8193, 524_285, 1] {
        let n = books.read(offset as u32, &mut out);
        assert_eq!(n, out.len().min(expected.len() - offset));
        assert_eq!(&out[..n], &expected[offset..offset + n]);
    }
}

#[test]
fn rejects_unsupported_xml_and_truncated_text() {
    let card = Card::new();
    for text in [
        b"<body>unfinished".as_slice(),
        b"<body><p>\xff</p></body>",
        b"<body>&bad;</body>",
        b"<!DOCTYPE FictionBook><body>X</body>",
        b"<body><!-- broken",
        b"<body></body>",
    ] {
        card.add("broken.fb2", text);
        let mut books = card.scan();
        assert!(!books.open(0));
    }
}

#[test]
fn game_saves_recover_from_torn_writes_without_touching_other_progress() {
    let card = Card::new();
    let books = card.scan();
    assert!(books.load_game().is_none());
    fs::create_dir(card.path(".saves")).unwrap();
    let other = card.path(".saves/viy-black-book.sav");
    fs::write(&other, b"another campaign").unwrap();
    assert!(books.save_game(&[1; 48]));
    assert!(books.save_game(&[1; 48]));
    let second = card.path("progress/x4-viy-1.a");
    assert!(!second.exists());
    assert!(books.save_game(&[2; 48]));
    assert_eq!(card.scan().load_game(), Some([2; 48]));
    fs::write(second, b"partial write").unwrap();
    assert_eq!(card.scan().load_game(), Some([1; 48]));
    assert_eq!(fs::read(other).unwrap(), b"another campaign");
    assert!(!Books::new().save_game(&[3; 48]));
}

#[test]
fn sidecar_cover_has_exact_binary_dimensions_and_size() {
    let card = Card::new();
    card.add("Бір.txt", "Үлгі");
    let mut pixels = [0; 768];
    let mut data = b"P4\n64 96\n".to_vec();
    data.extend([0x5a; 768]);
    card.add("Бір.pbm", &data);
    let shelf = card.scan();
    assert_eq!(shelf.len(), 1);
    assert_eq!(shelf.cover(0, &mut pixels), Some(()));
    assert_eq!(pixels, [0x5a; 768]);
    assert!(shelf.cover(1, &mut pixels).is_none());
    card.add("Бір.pbm", &data[..data.len() - 1]);
    assert!(shelf.cover(0, &mut pixels).is_none());
    data[3] = b'9';
    card.add("Бір.pbm", &data);
    assert!(shelf.cover(0, &mut pixels).is_none());
    data[3] = b'6';
    data.push(0);
    card.add("Бір.pbm", &data);
    assert!(shelf.cover(0, &mut pixels).is_none());
}

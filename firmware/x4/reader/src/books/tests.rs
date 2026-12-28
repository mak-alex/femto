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
        books.set_root(self.0.to_str().unwrap());
        books.root.push("/folioink").unwrap();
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
fn card_includes_root_but_never_follows_links_and_bounds_the_shelf() {
    let card = Card::new();
    fs::write(card.0.join("outside.txt"), "outside").unwrap();
    let mut books = card.scan();
    assert_eq!(books.len(), 1);
    assert_eq!(books.title(0), "outside");
    assert!(!books.open(1));
    assert!(!books.save(0, None));
    card.add("Жұлдыз.TxT", "Үлгі");
    card.add("Another.FB2", "");
    card.add("sample.epub", "");
    card.add(".temporary.txt", "");
    fs::create_dir(card.path("books/folder.txt")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(card.0.join("outside.txt"), card.path("books/link.txt")).unwrap();
    assert!(books.scan());
    assert_eq!(books.len(), 3);
    assert_eq!(books.unsupported(), 1);
    assert!(!books.truncated());
    assert_eq!(books.title(0), "Another");
    assert_eq!(books.title(1), "outside");
    assert_eq!(books.title(2), "Жұлдыз");
    assert_eq!(books.title(3), "");
    assert_eq!(
        [books.format(0), books.format(2), books.format(3)],
        ["FB2", "TXT", ""]
    );
    assert_ne!(books.file_key(0), books.file_key(1));
    assert_eq!(books.file_key(3), 0);
    assert!(!books.open(0));
    assert!(books.open(1));
    for n in 0..100 {
        card.add(&format!("{n}.txt"), "Example");
    }
    assert!(books.scan());
    assert_eq!(books.len(), MAX_FILES);
    assert!(books.truncated());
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

#[test]
fn card_scan_preserves_legacy_keys_and_separates_same_named_files_and_covers() {
    let card = Card::new();
    let old = hash(FNV_OFFSET, "Кітап.txt".as_bytes());
    let text = "One book. Two folders. Three copies.";
    card.add("Кітап.txt", text);
    let mut shelf = card.scan();
    assert_eq!(shelf.file_key(0), old);
    assert!(shelf.open(0));
    assert_eq!(
        shelf.identity,
        hash(
            hash(old, &(text.len() as u32).to_le_bytes()),
            text.as_bytes()
        )
    );
    assert!(shelf.save(1, Some(3)));
    let paths = ["", "books", "старое/Архив/Проза", "folioink/books/romans"];
    for (i, folder) in paths.iter().enumerate() {
        let dir = card.0.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Кітап.txt"), text).unwrap();
        let mut image = b"P4\n64 96\n".to_vec();
        image.extend([i as u8 + 1; 768]);
        fs::write(dir.join("Кітап.pbm"), image).unwrap();
    }
    assert!(shelf.scan());
    assert_eq!(shelf.len(), 5);
    assert!(!shelf.truncated());
    let mut keys = Vec::new();
    for i in 0..shelf.len() {
        let key = shelf.file_key(i);
        assert!(!keys.contains(&key));
        keys.push(key);
        assert_eq!(shelf.title(i), "Кітап");
        assert!(shelf.open(i));
        let mut cover = [0; 768];
        if key == old {
            assert_eq!((shelf.saved_position(), shelf.bookmark()), (1, Some(3)));
            assert!(shelf.cover(i, &mut cover).is_none());
        } else {
            assert_eq!((shelf.saved_position(), shelf.bookmark()), (0, None));
            assert_eq!(shelf.cover(i, &mut cover), Some(()));
            assert!((1..=4).contains(&cover[0]));
            assert!(shelf.save(i as u32 + 4, Some(0)));
        }
    }
    assert!(keys.contains(&old));
    let mut again = card.scan();
    for i in 0..again.len() {
        assert!(again.open(i));
        assert_eq!(
            again.saved_position(),
            if again.file_key(i) == old {
                1
            } else {
                i as u32 + 4
            }
        );
    }
}

#[test]
fn legacy_import_wins_when_card_exceeds_shelf_or_path_budget() {
    let card = Card::new();
    for n in 0..90 {
        fs::write(card.0.join(format!("{n}.txt")), "unused").unwrap();
    }
    card.add("Z.txt", "imported");
    let mut books = card.scan();
    assert_eq!(books.len(), MAX_FILES);
    assert!(books.truncated());
    assert_eq!(books.title(MAX_FILES - 1), "Z");
    assert!(books.open(MAX_FILES - 1));
    let mut out = [0; 8];
    assert_eq!(books.read(0, &mut out), 8);
    assert_eq!(&out, b"imported");
    let long = Card::new();
    for n in 0..60 {
        long.add(&format!("{n}-{}.txt", "A".repeat(130)), "text");
    }
    let books = long.scan();
    assert!(books.truncated() && books.len() < MAX_FILES && books.used <= NAME_POOL);
}

#[test]
fn unsupported_formats_and_hidden_and_deep_paths_do_not_impersonate_empty_cards() {
    let card = Card::new();
    for path in [
        ".trash",
        "System Volume Information",
        "$recycle.bin",
        "__MACOSX",
        "LOST.DIR",
        "folioink/progress",
    ] {
        fs::create_dir_all(card.0.join(path)).unwrap();
        fs::write(card.0.join(path).join("system.txt"), "ignore").unwrap();
    }
    for name in [
        "a.Epub",
        "b.fb2.Zip",
        "c.zIP",
        "d.FBZ",
        "e.XTC",
        "f.xTch",
        "g.Xth",
        ".secret.txt",
        "notes.ini",
    ] {
        fs::write(card.0.join(name), b"test").unwrap();
    }
    let mut books = card.scan();
    assert_eq!(books.len(), 0);
    assert!(!books.truncated());
    assert_eq!(books.unsupported(), 7);
    let d8 = card.0.join("a/b/c/d/e/f/g/h");
    fs::create_dir_all(d8.join("i")).unwrap();
    fs::write(d8.join("i/outside.txt"), "ignored").unwrap();
    fs::write(d8.join("valid.FB2"), "<body>text</body>").unwrap();
    assert!(books.scan());
    assert_eq!(books.len(), 1);
    assert_eq!(books.title(0), "valid");
    assert!(books.open(0));
    assert!(books.truncated());
    assert_eq!(books.unsupported(), 7);
}

#[cfg(unix)]
#[test]
fn card_never_follows_linked_legacy_or_nested_folders_or_files() {
    use std::os::unix::fs::symlink;
    let card = Card::new();
    let outer = Card::new();
    outer.add("secret.txt", "ignored");
    symlink(outer.path(""), card.0.join("folioink")).unwrap();
    symlink(outer.0.join("folioink/books"), card.0.join("other")).unwrap();
    symlink(outer.path("books/secret.txt"), card.0.join("link.txt")).unwrap();
    let books = card.scan();
    assert_eq!(books.len(), 0);
    assert!(!books.save_settings(b"unsafe"));
    assert!(!outer.path("progress").exists());
    assert!(!outer.path("settings.bin").exists());
}

#[test]
fn scan_uses_only_the_explicit_host_root() {
    let card = Card::new();
    card.add("local.txt", "safe");
    fs::write(card.0.join("sibling.txt"), "not on the virtual card").unwrap();
    let mut shelf = Books::new();
    shelf.set_root(card.path("").to_str().unwrap());
    assert!(shelf.scan());
    assert_eq!(shelf.len(), 1);
    assert_eq!(shelf.title(0), "local");
    shelf.set_root("");
    assert!(!shelf.scan());
    assert_eq!(shelf.len(), 0);
}

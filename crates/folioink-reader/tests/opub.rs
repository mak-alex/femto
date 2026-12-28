//! A tiny synthetic BFPE v3 file, assembled without an external converter.
use folioink_reader::{
    document::{Block, Document, is_book},
    state::{Library, LibraryScan},
};
use std::fs;

fn word(b: &mut [u8], i: usize, n: usize) {
    b[i..i + 4].copy_from_slice(&(n as u32).to_le_bytes());
}

fn string(b: &mut Vec<u8>, at: usize, s: &str) {
    let n = b.len() - at;
    word(b, at, n);
    b.extend_from_slice(&(s.len() as u32).to_le_bytes());
    b.extend_from_slice(s.as_bytes());
    b.push(0);
    b.resize(b.len().next_multiple_of(4), 0);
}

fn fixture(lines: usize) -> Vec<u8> {
    metadata_fixture(lines, "Рассвет", "Анна Орлова, Семён Юдин")
}

fn metadata_fixture(lines: usize, title: &str, creator: &str) -> Vec<u8> {
    build_fixture(lines, title, creator, None)
}

fn build_fixture(lines: usize, title: &str, creator: &str, reference: Option<&str>) -> Vec<u8> {
    let mut b = vec![0; 256];
    word(&mut b, 0, 36);
    word(&mut b, 36, 28);
    b[40..48].copy_from_slice(b"\0\x01\0\x03BFPE");
    let mut records = vec![];
    for i in 0..lines {
        let pos = b.len();
        b.resize(pos + 44, 0);
        word(&mut b, pos, 12);
        b[pos + 19] = 1;
        word(&mut b, pos + 20, 12);
        if i == 0
            && let Some(id) = reference
        {
            b.resize(pos + 68, 0);
            b[pos + 19] = 4;
            b[pos + 40] = 1; // target paragraph
            word(&mut b, pos + 48, 8);
            string(&mut b, pos + 52, id);
            string(&mut b, pos + 60, "[1]");
            records.push((pos - 256, b.len() - pos));
            b.resize(b.len().next_multiple_of(8), 0);
            continue;
        }
        word(&mut b, pos + 40, if i == 0 { 6 } else { 10 });
        string(
            &mut b,
            pos + 36,
            if i == 0 {
                "Рассвет"
            } else {
                "Сосны шелестят над рекой."
            },
        );
        records.push((pos - 256, b.len() - pos));
        b.resize(b.len().next_multiple_of(8), 0);
    }
    let info = b.len() - 256;
    for i in 0..lines {
        let heading = i == 0 || (reference.is_some() && matches!(i, 1 | 4));
        for x in [1, if heading { 5 } else { 9 }, 0, i, 1] {
            b.extend_from_slice(&(x as u32).to_le_bytes());
        }
    }
    b.resize(b.len().next_multiple_of(8), 0);
    let runs = b.len() - 256;
    for (pos, len) in records {
        b.extend_from_slice(&(pos as u32).to_le_bytes());
        b.extend_from_slice(&(len as u32).to_le_bytes());
    }
    let descriptor = b.len();
    b.resize(descriptor + 92, 0);
    word(&mut b, descriptor, 28);
    let r = descriptor + 28;
    for (i, v) in [
        256,
        descriptor - 256,
        info,
        lines * 20,
        0,
        info,
        info + lines * 20,
        0,
        runs,
        lines * 8,
        lines,
        lines,
    ]
    .iter()
    .enumerate()
    {
        word(&mut b, r + 8 + 4 * i, *v);
    }
    b.resize(b.len().next_multiple_of(8), 0);
    let toc = b.len();
    b.resize(toc + 32, 0);
    word(&mut b, toc, 16);
    b[toc + 20] = 1;
    string(&mut b, toc + 24, "Рассвет");
    string(&mut b, toc + 28, "ch0.xhtml#b0");
    let dir = b.len();
    word(&mut b, 56, dir);
    word(&mut b, 60, 8);
    b.resize(dir + 8, 0);
    word(&mut b, dir, toc);
    word(&mut b, dir + 4, dir - toc);
    let meta = b.len();
    b.resize(meta + 36, 0);
    word(&mut b, meta, 12);
    word(&mut b, meta + 16, 4);
    word(&mut b, meta + 20, 3);
    for (i, (key, val)) in [("title", title), ("creator", creator), ("language", "ru")]
        .iter()
        .enumerate()
    {
        let at = meta + 24 + i * 4;
        let pos = b.len();
        word(&mut b, at, pos - at);
        b.resize(pos + 12, 0);
        string(&mut b, pos + 4, key);
        string(&mut b, pos + 8, val);
    }
    let dir = b.len();
    word(&mut b, 48, meta);
    word(&mut b, 52, dir - meta);
    b.resize(dir + 8, 0);
    word(&mut b, 64, dir);
    word(&mut b, 68, 8);
    word(&mut b, dir, descriptor);
    word(&mut b, dir + 4, 92);
    word(&mut b, 96, dir + 8);
    b
}

#[test]
fn opub_markers_resolve_to_one_numbered_note() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.opub");
    for id in ["#n_1", "ch0.xhtml#footnote1", "ch0.xhtml#b1"] {
        fs::write(&path, build_fixture(6, "Север", "Автор", Some(id))).unwrap();
        let mut doc = Document::open(&path).unwrap();
        let src = doc.chapter(0).unwrap();
        let link = &src.links[0];
        assert_eq!(link.noteref, !id.ends_with("#b1"));
        assert_eq!(link.label, "[1]");
        if link.noteref {
            let (chapter, pos) = doc.resolve_note(&src.href, &link.href).unwrap();
            let note = &chapter.notes[0];
            assert_eq!(pos, note.start);
            assert_eq!((pos.block, note.end.block), (1, 4));
        }
    }
}

#[test]
fn mixed_case_opub_has_the_same_title_and_coauthors_in_preview_and_reader() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("book.OPuB");
    fs::write(&p, fixture(3)).unwrap();
    assert!(is_book(&p));
    let mut scan = LibraryScan::refresh(dir.path(), 32).unwrap();
    let library = loop {
        if let Some(library) = scan.step().unwrap() {
            break library;
        }
    };
    assert_eq!(library.entries[0].metadata.title, "Рассвет");
    let mut book = Document::open(&p).unwrap();
    assert_eq!(book.metadata.tags.authors, ["Анна Орлова", "Семён Юдин"]);
    assert_eq!(book.metadata.language, "ru");
    assert_eq!(book.metadata.id, library.entries[0].metadata.id);
    let heading = &book.metadata.contents[0];
    assert_eq!(heading.title, "Рассвет");
    let href = heading.href.clone();
    assert_eq!(book.resolve_link("", &href).unwrap().chapter, 0);
    let ch = book.chapter(0).unwrap();
    assert_eq!(ch.blocks.len(), 3);
    assert!(matches!(&ch.blocks[0],Block::Text(t) if t.text=="Рассвет" && t.spans[0].style.bold));
    assert!(matches!(&ch.blocks[2],Block::Text(t) if t.text=="Сосны шелестят над рекой."));
    assert_eq!(Library::scan(dir.path()).unwrap().entries.len(), 1);
}

#[test]
fn omnibus_volumes_use_the_unambiguous_series_even_from_a_warm_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let refresh = || {
        let mut scan = LibraryScan::refresh(root, 32).unwrap();
        loop {
            if let Some(library) = scan.step().unwrap() {
                assert!(library.errors.is_empty(), "{:?}", library.errors);
                break (library, scan.cache_hits());
            }
        }
    };
    for n in ["I", "II", "3", "IV"] {
        let title = format!("Звёздный путь: Омнибус. Том {n}");
        fs::write(
            root.join(format!("{n}.opub")),
            metadata_fixture(3, &title, "Алексей Котов, Анна Орлова"),
        )
        .unwrap();
    }
    let (opub, hits) = refresh();
    assert_eq!((opub.entries.len(), hits), (4, 0));
    assert!(
        opub.entries
            .iter()
            .all(|entry| entry.metadata.tags.series[0].name == "Звёздный путь")
    );

    // A second format of the first volume is the only book with a sequence.
    let path = root.join("one.fb2");
    fs::write(
        &path,
        r#"<FictionBook><description><title-info>
        <book-title>Звездный путь: Омнибус. Том I</book-title>
        <sequence name="Цикл: Звездный путь"/>
        </title-info></description><body><p>Глава</p></body></FictionBook>"#,
    )
    .unwrap();
    let (mixed, hits) = refresh();
    assert_eq!(hits, 4);
    let cache = root.join(".folioink-library-cache.json");
    let original = fs::read(&cache).unwrap();
    for library in [
        mixed,
        Library::scan(root).unwrap(),
        Library::load_cached(root, 32).unwrap(),
    ] {
        assert_eq!(library.entries.len(), 5);
        assert_eq!(library.search("Цикл: Звёздный путь").len(), 5);
        let mut numbers = Vec::new();
        for entry in &library.entries {
            let tags = &entry.metadata.tags;
            assert_eq!(tags.series.len(), 1);
            assert_eq!(tags.series[0].name, "Цикл: Звездный путь");
            numbers.push(tags.series[0].number.as_deref().unwrap());
        }
        numbers.sort();
        assert_eq!(numbers, ["3", "I", "I", "II", "IV"]);
    }
    assert_eq!(fs::read(&cache).unwrap(), original);
    fs::remove_file(path).unwrap();
    let (opub, hits) = refresh();
    assert_eq!(hits, 4);
    assert!(
        opub.entries
            .iter()
            .all(|entry| entry.metadata.tags.series[0].name == "Звёздный путь")
    );
}

#[test]
fn long_sections_can_be_read_backwards_without_losing_any_paragraphs() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("book.opub");
    fs::write(&p, fixture(4100)).unwrap();
    let mut book = Document::open(p).unwrap();
    assert!(book.document_count() > 1);
    let count: usize = (0..book.document_count())
        .rev()
        .map(|i| book.chapter(i).unwrap().blocks.len())
        .sum();
    assert_eq!(count, 4100);
}

#[test]
fn invalid_bounds_and_unknown_versions_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("bad.opub");
    for i in [0, 40, 44, 48, 52, 56, 60, 64, 68, 96, 256, 276, 292] {
        let mut b = fixture(3);
        word(&mut b, i, u32::MAX as usize);
        fs::write(&p, b).unwrap();
        assert!(
            Document::open(&p).and_then(|mut d| d.chapter(0)).is_err(),
            "offset {i}"
        );
    }
}

#[test]
#[ignore = "requires a local OPUB library in FOLIOINK_OPUB_DIR"]
fn local_opub_books_and_internal_links() {
    use std::path::{Path, PathBuf};
    fn collect(root: &Path, books: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(root).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            let p = entry.path();
            if kind.is_dir() {
                collect(&p, books);
            } else if kind.is_file()
                && p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("opub"))
            {
                books.push(p);
            }
        }
    }
    let mut paths = vec![];
    collect(
        Path::new(&std::env::var_os("FOLIOINK_OPUB_DIR").unwrap()),
        &mut paths,
    );
    assert!(!paths.is_empty());
    let mut errors = 0;
    for path in paths {
        let check = || -> folioink_reader::Result<()> {
            let mut doc = Document::open(&path)?;
            let (mut links, mut images, mut bytes, mut warnings, mut paragraphs) = (0, 0, 0, 0, 0);
            let mut digest = crc32fast::Hasher::new();
            for i in 0..doc.document_count() {
                let ch = doc.chapter(i)?;
                for link in ch.links {
                    let pos = doc.resolve_link(&ch.href, &link.href)?;
                    if link.noteref {
                        let (chapter, target) = doc.resolve_note(&ch.href, &link.href)?;
                        assert_eq!(target, pos);
                        assert!(chapter.notes.iter().any(|range| range.contains(&pos)));
                    }
                    links += 1;
                }
                warnings += ch.warnings.len();
                for b in ch.blocks {
                    if let Block::Text(t) = b {
                        bytes += t.text.len();
                        paragraphs += 1;
                        digest.update(t.text.as_bytes());
                    } else {
                        images += 1;
                    }
                }
            }
            for target in &doc.metadata.contents.clone() {
                doc.resolve_link(&target.base, &target.href)?;
            }
            let cover = doc.cover().is_some();
            println!(
                "ok {} {} {} {} {} {} {} {} {} {:08x} {}",
                doc.document_count(),
                doc.metadata.contents.len(),
                links,
                images,
                warnings,
                bytes,
                paragraphs,
                cover,
                doc.metadata.id,
                digest.finalize(),
                path.display()
            );
            assert_eq!(warnings, 0);
            Ok(())
        };
        if let Err(e) = check() {
            println!("ERR {} {}", e, path.display());
            errors += 1;
        }
    }
    assert_eq!(errors, 0);
}

#[test]
fn numbered_opub_collections_only_replace_filename_placeholders() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("17.Антологии");
    fs::create_dir(&folder).unwrap();
    let stem = "01.04.Анна Орлова-Путь к маяку-1987";
    let path = folder.join(format!("{stem}.opub"));
    fs::write(&path, metadata_fixture(3, stem, "Без автора")).unwrap();
    let first = Document::open(&path).unwrap().metadata;
    assert_eq!(first.author, "Анна Орлова");
    assert_eq!(first.title, "Путь к маяку");
    assert_eq!(first.tags.series[0].name, "Антологии");
    assert_eq!(first.tags.series[0].number.as_deref(), Some("01.04"));
    fs::write(
        &path,
        metadata_fixture(3, &format!("{stem}.opub"), "Ирина Ежова"),
    )
    .unwrap();
    let real = Document::open(&path).unwrap().metadata;
    assert_eq!(real.author, "Ирина Ежова");
    assert_eq!(real.title, "Путь к маяку");
    fs::write(&path, fixture(2)).unwrap();
    assert_eq!(Document::open(&path).unwrap().metadata.title, "Рассвет");
    let flat = dir.path().join(format!("{stem}.opub"));
    fs::rename(&path, &flat).unwrap();
    assert!(
        Document::open(&flat)
            .unwrap()
            .metadata
            .tags
            .series
            .is_empty()
    );
    let plain = folder.join("01.Любой текст.opub");
    fs::rename(&flat, &plain).unwrap();
    assert!(
        Document::open(&plain)
            .unwrap()
            .metadata
            .tags
            .series
            .is_empty()
    );
}

#[test]
fn genre_layers_follow_content_even_on_warm_scans_and_leave_the_cache_clean() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("book.OPuB");
    fs::write(&path, fixture(3)).unwrap();
    let mut library = Library::scan_cached(root, 32).unwrap();
    let id = library.entries[0].metadata.id.clone();
    let source = root.join("picco-genres.tsv");
    let cache = root.join(".folioink-library-cache.json");
    let before = fs::read(&cache).unwrap();
    fs::write(
        &source,
        format!("{id}\tsf_fantasy,Приключения,sf_fantasy\n"),
    )
    .unwrap();
    let mut scan = LibraryScan::refresh(root, 32).unwrap();
    loop {
        if let Some(snapshot) = scan.step().unwrap() {
            library = snapshot;
            break;
        }
    }
    assert_eq!(scan.cache_hits(), 1);
    assert_eq!(
        library.entries[0].metadata.tags.genres,
        ["sf_fantasy", "Приключения"]
    );
    folioink_reader::inpx::export(root, &library).unwrap();
    let inpx = fs::read(root.join("folioink.inpx")).unwrap();
    let expected = "sf_fantasy:Приключения:".as_bytes();
    assert!(inpx.windows(expected.len()).any(|w| w == expected));
    library
        .set_custom_genres(root, 0, Some(vec!["Мой жанр".into()]))
        .unwrap();
    fs::write(&source, format!("{id}\tadventure\n")).unwrap();
    let mut library = Library::load_cached(root, 32).unwrap();
    assert_eq!(library.entries[0].metadata.tags.genres, ["Мой жанр"]);
    library.set_custom_genres(root, 0, None).unwrap();
    assert_eq!(library.entries[0].metadata.tags.genres, ["adventure"]);
    fs::remove_file(source).unwrap();
    let library = Library::load_cached(root, 32).unwrap();
    assert!(library.entries[0].metadata.tags.genres.is_empty());
    assert_eq!(fs::read(cache).unwrap(), before);
}

#[test]
fn broken_genre_layers_do_not_damage_the_catalog_or_unrelated_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("book.opub"), fixture(3)).unwrap();
    let library = Library::scan_cached(root, 32).unwrap();
    let id = &library.entries[0].metadata.id;
    fs::write(
        root.join("picco-genres.tsv"),
        format!("{id}\tsf\ninvalid\n"),
    )
    .unwrap();
    let target = root.join("custom-genres.tsv");
    fs::write(&target, "existing user file").unwrap();
    let mut library = Library::load_cached(root, 32).unwrap();
    assert_eq!(library.entries.len(), 1);
    assert_eq!(library.errors.len(), 2);
    assert!(library.entries[0].metadata.tags.genres.is_empty());
    assert!(
        library
            .set_custom_genres(root, 0, Some(vec!["sf".into()]))
            .is_err()
    );
    assert!(library.entries[0].metadata.tags.genres.is_empty());
    assert_eq!(fs::read_to_string(target).unwrap(), "existing user file");
}

#[test]
fn manual_override_of_matching_copies_can_restore_native_fb2_genres() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fb2 = "<FictionBook><description><title-info><genre>sf</genre><book-title>Лес</book-title></title-info></description><body><section><p>Шумели деревья.</p></section></body></FictionBook>";
    for name in ["book.fb2", "copy.fb2"] {
        fs::write(root.join(name), fb2).unwrap();
    }
    let library = Library::scan_cached(root, 32).unwrap();
    assert_eq!(library.entries.len(), 2);
    let id = &library.entries[0].metadata.id;
    fs::write(root.join("picco-genres.tsv"), format!("{id}\tadventure\n")).unwrap();
    let mut library = Library::load_cached(root, 32).unwrap();
    for values in [
        vec!["a,b".into()],
        vec!["sf".into(); 17],
        vec!["x".repeat(257)],
    ] {
        assert!(library.set_custom_genres(root, 0, Some(values)).is_err());
    }
    assert!(!root.join("custom-genres.tsv").exists());
    assert_eq!(library.entries[0].metadata.tags.genres, ["sf"]);
    library.set_custom_genres(root, 0, Some(vec![])).unwrap();
    assert!(
        library
            .entries
            .iter()
            .all(|e| e.metadata.tags.genres.is_empty())
    );
    let mut reloaded = Library::load_cached(root, 32).unwrap();
    assert!(
        reloaded
            .entries
            .iter()
            .all(|e| e.metadata.tags.genres.is_empty())
    );
    reloaded.set_custom_genres(root, 1, None).unwrap();
    assert!(
        reloaded
            .entries
            .iter()
            .all(|e| e.metadata.tags.genres == ["sf"])
    );
}

#[cfg(unix)]
#[test]
fn custom_layer_does_not_replace_a_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let book = root.join("book.opub");
    fs::write(&book, fixture(3)).unwrap();
    let mut library = Library::scan_cached(root, 32).unwrap();
    let target = root.join("custom-genres.tsv");
    std::os::unix::fs::symlink(&book, &target).unwrap();
    assert!(
        library
            .set_custom_genres(root, 0, Some(vec!["sf".into()]))
            .is_err()
    );
    assert!(target.is_symlink());
    assert_eq!(fs::read(book).unwrap(), fixture(3));
}

#[test]
fn a_card_sized_catalog_keeps_hash_matches_when_titles_are_sorted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for i in 0..395 {
        fs::write(
            root.join(format!("{i}.opub")),
            metadata_fixture(3, &format!("Том {i}"), "Мария Мирова"),
        )
        .unwrap();
    }
    let library = Library::scan_cached(root, 512).unwrap();
    assert_eq!(library.entries.len(), 395);
    let mut tsv = String::new();
    for (i, entry) in library
        .entries
        .iter()
        .enumerate()
        .rev()
        .filter(|(i, _)| i % 7 != 0)
    {
        tsv.push_str(&format!("{}\tЖанр {}\n", entry.metadata.id, i % 13));
    }
    fs::write(root.join("picco-genres.tsv"), tsv).unwrap();
    let mut scan = LibraryScan::refresh(root, 512).unwrap();
    let refreshed = loop {
        if let Some(snapshot) = scan.step().unwrap() {
            break snapshot;
        }
    };
    assert_eq!(scan.cache_hits(), 395);
    for snapshot in [refreshed, Library::load_cached(root, 512).unwrap()] {
        assert!(snapshot.errors.is_empty());
        assert_eq!(snapshot.entries.len(), 395);
        for (i, entry) in snapshot.entries.iter().enumerate() {
            if i % 7 == 0 {
                assert!(entry.metadata.tags.genres.is_empty());
            } else {
                assert_eq!(entry.metadata.tags.genres, [format!("Жанр {}", i % 13)]);
            }
        }
    }
}

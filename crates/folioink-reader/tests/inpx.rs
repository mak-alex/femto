use epub_stream::zip::StreamingZip;
use folioink_reader::{inpx, state::Library};
use std::{fs, path::Path};

fn read(root: &Path, name: &str) -> String {
    let mut zip = StreamingZip::new(fs::File::open(root.join("folioink.inpx")).unwrap()).unwrap();
    assert_eq!(zip.entries().count(), 4);
    let entry = zip.get_entry(name).unwrap().clone();
    let mut bytes = Vec::new();
    zip.read_file_to_writer(&entry, &mut bytes).unwrap();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn numbered_omnibus_exports_the_roman_suffix_as_a_numeric_series_position() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fb2 = r#"<FictionBook><description><title-info>
        <book-title>Река: Омнибус. Том IV</book-title>
        <sequence name="Мир: Река"/>
        </title-info></description><body><p>Один</p></body></FictionBook>"#;
    fs::write(root.join("book.fb2"), fb2).unwrap();
    let library = Library::scan(root).unwrap();
    inpx::export(root, &library).unwrap();
    assert!(read(root, "folioink.inp").contains("Река: Омнибус. Том IV\x04Мир: Река\x044\x04"));
    assert_eq!(
        library.entries[0].metadata.tags.series[0].number.as_deref(),
        Some("IV")
    );
}

#[test]
fn exports_nested_files_multiauthor_tags_and_updates_the_same_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("Книги")).unwrap();
    let fb2 = r#"<FictionBook><description><title-info>
        <genre>sf_space</genre><genre>sf</genre>
        <author><first-name>Анна</first-name><last-name>Орлова</last-name></author>
        <author><nickname>Кот</nickname></author>
        <book-title>Лёд: часть I</book-title><lang>ru</lang>
        <sequence name="Орбита" number="2"/>
        </title-info></description><body><section><p>Один</p></section></body></FictionBook>"#;
    fs::write(root.join("Книги/Том 2.fb2"), fb2).unwrap();
    inpx::export(root, &Library::scan(root).unwrap()).unwrap();
    assert!(read(root, "collection.info").starts_with("FolioInk\r\nfolioink\r\n0\r\n"));
    assert!(read(root, "version.info").trim().parse::<u64>().is_ok());
    assert_eq!(
        read(root, "structure.info"),
        "AUTHOR;GENRE;TITLE;SERIES;SERNO;FILE;SIZE;LIBID;DEL;EXT;DATE;LANG;FOLDER;\r\n"
    );
    let contents = read(root, "folioink.inp");
    assert_eq!(
        contents,
        format!(
            "Орлова,Анна,:Кот,,:\x04sf_space:sf:\x04Лёд: часть I\x04Орбита\x042\x04Том 2\x04{}\x041\x04\x04fb2\x04\x04ru\x04Книги\x04\r\n",
            fb2.len()
        )
    );
    fs::remove_file(root.join("Книги/Том 2.fb2")).unwrap();
    fs::write(
        root.join("book.fb2.zip"),
        include_bytes!("../../../tests/fixtures/russian.fb2.zip"),
    )
    .unwrap();
    fs::write(root.join("note.txt"), "текст").unwrap();
    let mut library = Library::scan(root).unwrap();
    for entry in &mut library.entries {
        entry.metadata.title = "title\x04part\r\nline".into();
        entry.metadata.author = "Том\x04\r\n Два".into();
    }
    inpx::export(root, &library).unwrap();
    let updated = read(root, "folioink.inp");
    assert_eq!(updated.lines().count(), 2);
    assert!(
        updated
            .lines()
            .all(|line| line.matches('\x04').count() == 13)
    );
    assert!(updated.contains("\x04fb2.zip\x04"));
    assert!(updated.contains("\x04txt\x04"));
    assert!(!updated.contains("Орбита"));
    assert!(read(root, "collection.info").contains("\r\n1\r\n"));
}

#[cfg(unix)]
#[test]
fn preserves_an_interrupted_temp_and_does_not_follow_a_symlink() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let book = root.join("book.txt");
    let unrelated = root.join(".folioink.inpx.tmp");
    fs::write(&book, "book").unwrap();
    fs::write(&unrelated, "unrelated").unwrap();
    let library = Library::scan(root).unwrap();
    inpx::export(root, &library).unwrap();
    assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated");
    let index = root.join("folioink.inpx");
    let copy = root.join("other.inpx");
    fs::rename(&index, &copy).unwrap();
    symlink(&copy, &index).unwrap();
    assert!(inpx::export(root, &library).is_err());
    assert!(index.is_symlink());
}

#[test]
fn export_preserves_existing_files_and_rejects_incomplete_or_outside_data() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let book = root.join("book.txt");
    fs::write(&book, "book").unwrap();
    let mut library = Library::scan(root).unwrap();
    let index = root.join("folioink.inpx");
    fs::write(&index, "a different index").unwrap();
    assert!(inpx::export(root, &library).is_err());
    assert_eq!(fs::read(&index).unwrap(), b"a different index");
    fs::remove_file(&index).unwrap();
    inpx::export(root, &library).unwrap();
    let snapshot = fs::read(&index).unwrap();
    library.truncated = true;
    assert!(inpx::export(root, &library).is_err());
    library.truncated = false;
    fs::remove_file(&book).unwrap();
    assert!(inpx::export(root, &library).is_err());
    let outside = tempfile::tempdir().unwrap();
    library.entries[0].path = outside.path().join("outside.txt");
    fs::write(&library.entries[0].path, "book").unwrap();
    assert!(inpx::export(root, &library).is_err());
    assert_eq!(fs::read(&index).unwrap(), snapshot);
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}

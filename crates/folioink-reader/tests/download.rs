use folioink_reader::download::{MAX_BYTES, Staged};
use std::{
    fs,
    io::{self, Write},
};
const BOOK: &[u8] = include_bytes!("../../../tests/fixtures/sample.epub");
#[test]
fn validated_publication_never_replaces_existing_book() {
    let root = tempfile::tempdir().unwrap();
    let mut first = Staged::new(root.path()).unwrap();
    first.write_all(BOOK).unwrap();
    let ready = first.validate().unwrap();
    assert_eq!(ready.bytes, BOOK.len() as u64);
    let path = ready.publish(|src, dst| fs::hard_link(src, dst)).unwrap();
    assert_eq!(fs::read(&path).unwrap(), BOOK);
    assert!(
        path.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("book-")
    );
    let mut second = Staged::new(root.path()).unwrap();
    second.write_all(BOOK).unwrap();
    let second = second.validate().unwrap();
    fs::write(&path, b"preserve existing file").unwrap();
    assert!(second.publish(|src, dst| fs::hard_link(src, dst)).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"preserve existing file");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}
#[test]
fn errors_and_abandoned_results_remove_only_owned_staging_files() {
    let root = tempfile::tempdir().unwrap();
    let stale = root.path().join(".folioink-download-stale.part");
    fs::write(&stale, b"preserve").unwrap();
    let mut invalid = Staged::new(root.path()).unwrap();
    invalid.write_all(b"not an epub").unwrap();
    assert!(invalid.validate().is_err());
    let mut partial = Staged::new(root.path()).unwrap();
    partial.write_all(b"partial").unwrap();
    drop(partial);
    let mut abandoned = Staged::new(root.path()).unwrap();
    abandoned.write_all(BOOK).unwrap();
    drop(abandoned.validate().unwrap());
    let mut failed = Staged::new(root.path()).unwrap();
    failed.write_all(BOOK).unwrap();
    assert!(
        failed
            .validate()
            .unwrap()
            .publish(|_, _| Err(io::Error::other("injected publication failure")))
            .is_err()
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    assert_eq!(fs::read(stale).unwrap(), b"preserve");
}
#[test]
fn oversized_single_write_is_rejected_before_storage_changes() {
    let root = tempfile::tempdir().unwrap();
    let mut staged = Staged::new(root.path()).unwrap();
    assert!(staged.write(&vec![0; MAX_BYTES as usize + 1]).is_err());
    let file = fs::read_dir(root.path()).unwrap().next().unwrap().unwrap();
    assert_eq!(file.metadata().unwrap().len(), 0);
    drop(staged);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn native_catalog_formats_are_validated_as_claimed_before_publication() {
    let root = tempfile::tempdir().unwrap();
    for (ext, bytes) in [
        (
            "fb2.zip",
            include_bytes!("../../../tests/fixtures/russian.fb2.zip").as_slice(),
        ),
        (
            "fb2",
            "<FictionBook><body><section><p>Русский текст.</p></section></body></FictionBook>"
                .as_bytes(),
        ),
        ("txt", "Привет, мир!".as_bytes()),
    ] {
        let mut staged = Staged::new(root.path()).unwrap();
        staged.write_all(bytes).unwrap();
        let ready = staged.validate_as(ext, || Ok(())).unwrap();
        let id = ready.metadata.id.clone();
        let file = ready
            .publish(|source, dest| fs::hard_link(source, dest))
            .unwrap();
        assert_eq!(file, root.path().join(format!("book-{id}.{ext}")));
        assert_eq!(fs::read(&file).unwrap(), bytes);
        let mut document = folioink_reader::document::Document::open(&file).unwrap();
        assert_eq!(document.metadata.id, id);
        document.chapter(0).unwrap();
    }
    for (ext, bytes) in [
        ("txt", BOOK),
        ("txt", b"  <!doctype HTML>"),
        ("txt", b""),
        ("fb2", BOOK),
        ("fb2.zip", BOOK),
        ("fb2", b"not a book"),
        ("../bad", BOOK),
    ] {
        let mut staged = Staged::new(root.path()).unwrap();
        staged.write_all(bytes).unwrap();
        assert!(staged.validate_as(ext, || Ok(())).is_err(), "{ext}");
    }
    let mut cancelled = Staged::new(root.path()).unwrap();
    cancelled.write_all(BOOK).unwrap();
    assert!(
        cancelled
            .validate_as("epub", || Err(io::ErrorKind::ConnectionAborted.into()))
            .is_err()
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 3);
}

#[test]
fn fictionbook_container_comes_from_the_validated_payload() {
    let root = tempfile::tempdir().unwrap();
    for (advertised, actual, bytes) in [
        (
            "fb2",
            "fb2.zip",
            include_bytes!("../../../tests/fixtures/russian.fb2.zip").as_slice(),
        ),
        (
            "fb2.zip",
            "fb2",
            b"<FictionBook><body><section><p>Hello</p></section></body></FictionBook>",
        ),
    ] {
        let mut staged = Staged::new(root.path()).unwrap();
        staged.write_all(bytes).unwrap();
        let ready = staged.validate_as(advertised, || Ok(())).unwrap();
        let path = ready.publish(|src, dest| fs::hard_link(src, dest)).unwrap();
        assert!(path.to_string_lossy().ends_with(actual));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

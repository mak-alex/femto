use folioink_rpg::{Status, scan, workshop::Draft};
use std::fs;

#[test]
fn trial_is_hidden_and_playing_it_does_not_advance_a_published_copy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut d = Draft::new(true);
    d.words.insert("Берег".into(), "Bank".into());
    let trial = d.stage(root).unwrap();
    let mut a = trial.adventure().clone();
    a.set_language("en").unwrap();
    a.prefer_language(Some("en")).unwrap();
    assert_eq!(a.start(0, 123).unwrap().view.mud.unwrap().room, "Bank");
    assert!(scan(root).unwrap().is_empty());
    trial.publish().unwrap();
    assert_eq!(fs::read_dir(root.join("games")).unwrap().count(), 1);
    let copy = scan(root).unwrap().remove(0);
    assert_eq!(copy.status, Status::Fresh);
    assert_eq!(copy.preferred_language(), None);
    assert_eq!(Draft::open(&copy).unwrap().words, d.words);
    assert!(!root.join(".saves").exists());
}

#[test]
fn viy_roundtrip_reindexes_and_keeps_saves_and_art() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("games")).unwrap();
    let src = root.join("games/black.fquest");
    let bytes = include_bytes!("fixtures/Вий — Чёрная книга.fquest");
    fs::write(&src, bytes).unwrap();
    let source = scan(root).unwrap().remove(0);
    source.start(0, 3).unwrap();
    let mut draft = Draft::open(&source).unwrap();
    draft.data["world"]["rooms"][0]["title"] = "Ворота".into();
    let trial = draft.stage(root).unwrap();
    let a = trial.adventure();
    assert_ne!(a.id, source.id);
    assert_eq!(a.cover().unwrap(), source.cover().unwrap());
    assert_eq!(a.start(0, 1).unwrap().view.mud.unwrap().room, "Ворота");
    let id = trial.publish().unwrap();
    let copy = scan(root)
        .unwrap()
        .into_iter()
        .find(|a| a.id == id)
        .unwrap();
    let reopened = Draft::open(&copy).unwrap();
    assert_eq!(reopened.data["world"], draft.data["world"]);
    assert_eq!(reopened.words, draft.words);
    assert_ne!(source.resume().unwrap().view.mud.unwrap().room, "Ворота");
    assert_eq!(fs::read(&src).unwrap(), bytes);
}

#[test]
fn invalid_links_and_destination_races_never_overwrite_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut d = Draft::new(false);
    d.data["world"]["rooms"][1]["actions"][0]["success"]["ending"] = "missing".into();
    assert!(d.stage(root).is_err());
    assert_eq!(fs::read_dir(root.join("games")).unwrap().count(), 0);
    let trial = Draft::new(false).stage(root).unwrap();
    let path = root
        .join("games")
        .join(format!("{}.fquest", trial.adventure().id));
    fs::write(&path, b"owned").unwrap();
    assert!(trial.publish().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"owned");
}

#[test]
fn reject_over_budget_page_before_parsing_it_or_writing_a_trial() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let mut bytes = include_bytes!("fixtures/Вий — Чёрная книга.fquest").to_vec();
    let table = 24 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let page = bytes[table..]
        .as_chunks_mut::<48>()
        .0
        .iter_mut()
        .find(|e| e[0] == 4)
        .unwrap();
    page[40..44].copy_from_slice(&(209u32 * 1024).to_le_bytes());
    fs::write(games.join("huge.fquest"), &bytes).unwrap();
    let a = scan(root).unwrap().remove(0);
    let err = Draft::open(&a).err().unwrap().to_string();
    assert!(err.contains("208 KiB"), "{err}");
    assert_eq!(fs::read_dir(games).unwrap().count(), 1);
}

use folioink_rpg::{Adventure, SHELF_LIMIT, Status, scan};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const SAMPLE: &[u8] = include_bytes!("fixtures/Вий.fquest");

fn install() -> (TempDir, Adventure) {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("games")).unwrap();
    fs::write(root.path().join("games/story.fquest"), SAMPLE).unwrap();
    let list = scan(root.path()).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].status, Status::Fresh);
    (root, list.into_iter().next().unwrap())
}
fn slot(root: &Path, n: usize) -> PathBuf {
    fs::read_dir(root.join(".saves"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.to_string_lossy().ends_with(&format!(".{n}.sav")))
        .unwrap()
}
#[test]
fn game_resources_level_restart_and_ending() {
    let (root, a) = install();
    assert_eq!(a.title, "Вий");
    assert_eq!(a.author, "Николай Гоголь");
    assert_eq!(a.roles().unwrap().len(), 3);
    assert_eq!(a.cover().unwrap().len(), 8856);
    assert!(a.start(3, 1).is_err());
    let mut g = a.start(0, 1).unwrap();
    assert_eq!(g.scene_id(), "yard");
    assert_eq!(g.view.art.as_deref(), Some(a.cover().unwrap().as_slice()));
    assert_eq!(g.view.hp, 5);
    assert_eq!(g.view.gold, 2);
    assert!(g.raise(0).is_err());
    assert!(g.advance().is_err());
    for index in [2, 0, 0] {
        g.choose(index).unwrap();
    }
    assert_eq!(g.view.turn, 3);
    assert_eq!((g.view.level, g.view.xp, g.view.points), (2, 0, 1));
    assert_eq!((g.view.hp, g.view.max_hp, g.view.gold), (6, 6, 1));
    assert_eq!(g.view.choices[0].chance, Some(28));
    assert!(g.raise(3).is_err());
    g.raise(2).unwrap();
    assert_eq!(g.view.choices[0].chance, Some(42));
    assert!(g.raise(2).is_err());
    let mut g = a.resume().unwrap();
    assert_eq!(g.view.values, [2, 4, 2]);
    g.choose(2).unwrap();
    assert!(!g.view.choices[0].enabled);
    assert!(g.choose(0).is_err());
    g.choose(1).unwrap();
    assert_eq!(g.scene_id(), "dawn");
    assert_eq!(g.status(), Status::Finished(5));
    assert!(g.choose(0).is_err());
    assert_eq!(scan(root.path()).unwrap()[0].status, Status::Finished(5));
    fs::rename(
        root.path().join("games/story.fquest"),
        root.path().join("games/Книга.FQUEST"),
    )
    .unwrap();
    let a = &scan(root.path()).unwrap()[0];
    assert_eq!(a.resume().unwrap().scene_id(), "dawn");
    let mut new = a.start(2, 1).unwrap();
    assert_eq!(new.view.turn, 0);
    assert!(!new.view.choices[0].enabled);
    assert!(new.choose(0).is_err());
    assert_eq!(fs::read_dir(root.path().join(".saves")).unwrap().count(), 2);
}

#[test]
fn dice_and_next_seed_survive_reload_and_broken_save() {
    let (root, a) = install();
    let mut g = a.start(0, 17).unwrap();
    g.choose(2).unwrap();
    assert_eq!(g.view.choices[1].chance, Some(83));
    g.choose(1).unwrap();
    let roll = g.view.roll.clone().unwrap();
    assert_eq!(roll.dice, [2, 5]);
    assert_eq!(roll.total, 11);
    assert!(roll.success);
    let mut restored = a.resume().unwrap();
    assert_eq!(restored.view.roll, Some(roll.clone()));
    assert!(restored.choose(1).is_err());
    assert!(restored.raise(1).is_err());
    restored.advance().unwrap();
    assert_eq!(restored.view.turn, 2);
    assert!(g.advance().is_err()); // stale game cannot overwrite the active one
    let newest = slot(root.path(), 0);
    let mut bad = fs::read(&newest).unwrap();
    bad[8] ^= 1;
    fs::write(newest, bad).unwrap();
    let mut old = a.resume().unwrap();
    assert_eq!(old.view.roll, Some(roll));
    old.advance().unwrap();
    old.choose(0).unwrap();
    old.choose(0).unwrap();
    assert_eq!(old.view.roll.as_ref().unwrap().dice, [3, 2]);
    assert!(!old.view.roll.as_ref().unwrap().success);
    old.advance().unwrap();
    old.choose(2).unwrap();
    assert_eq!(old.status(), Status::Playing(5));
    let mut last = a.resume().unwrap();
    assert_eq!(last.view.roll.as_ref().unwrap().dice, [5, 2]);
    last.advance().unwrap();
    assert_eq!(last.status(), Status::Finished(5));
}

#[test]
fn two_fresh_shelves_cannot_silently_replace_a_game() {
    let (root, first) = install();
    let second = &scan(root.path()).unwrap()[0];
    assert_eq!(second.status, Status::Fresh);
    let mut playing = first.start_if_empty(0, 17).unwrap();
    playing.choose(2).unwrap();
    assert!(second.start_if_empty(1, 23).is_err());
    let restored = second.resume().unwrap();
    assert_eq!(restored.view.role.id, "philosopher");
    assert_eq!(restored.view.turn, 1);
    assert_eq!(restored.scene_id(), "rise");
}

#[test]
fn both_bad_slots_require_explicit_restart() {
    let (root, a) = install();
    let mut g = a.start(1, 3).unwrap();
    g.choose(2).unwrap();
    for n in 0..2 {
        fs::write(slot(root.path(), n), b"partial").unwrap();
    }
    let a = &scan(root.path()).unwrap()[0];
    assert_eq!(a.status, Status::Damaged);
    assert!(a.resume().is_err());
    assert!(g.choose(0).is_err());
    assert_eq!(g.view.turn, 1);
    assert_eq!(a.start(2, 5).unwrap().view.turn, 0);
}

#[test]
fn files_are_independent_and_bad_modules_reported() {
    let root = tempdir().unwrap();
    assert!(scan(root.path()).unwrap().is_empty());
    let (root, a) = install();
    let mut g = a.start(1, 3).unwrap();
    let dir = root.path().join("games");
    fs::write(dir.join("skip.txt"), b"").unwrap();
    fs::write(dir.join("broken.fquest"), b"").unwrap();
    let list = scan(root.path()).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        list.iter().filter(|b| b.status == Status::Invalid).count(),
        1
    );
    assert!(g.choose(99).is_err());
    let mut bad = SAMPLE.to_vec();
    // Corrupt the next scene; it should only be read on entering that scene.
    let begin = bad
        .windows(11)
        .position(|w| w == br#""id":"rise""#)
        .unwrap();
    bad[begin + 7] ^= 1;
    fs::write(dir.join("story.fquest"), bad).unwrap();
    assert!(g.choose(2).is_err());
    assert_eq!(g.view.turn, 0);
    assert_eq!(a.resume().unwrap().scene_id(), "yard");
}

#[cfg(unix)]
#[test]
fn do_not_follow_save_links() {
    use std::os::unix::fs::symlink;
    let (root, a) = install();
    let elsewhere = tempdir().unwrap();
    let saves = root.path().join(".saves");
    symlink(elsewhere.path(), &saves).unwrap();
    assert!(a.start(1, 3).is_err());
    assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    fs::remove_file(&saves).unwrap();
    let mut g = a.start(1, 3).unwrap();
    let active = slot(root.path(), 1);
    let other = elsewhere.path().join("another.sav");
    fs::rename(&active, &other).unwrap();
    symlink(&other, &active).unwrap();
    assert!(a.resume().is_err());
    assert!(g.choose(1).is_err());
    assert_eq!(g.view.turn, 0);
}

#[test]
fn shelf_has_a_visible_memory_limit() {
    let root = tempdir().unwrap();
    let dir = root.path().join("games");
    fs::create_dir(&dir).unwrap();
    for i in 0..SHELF_LIMIT + 5 {
        fs::write(dir.join(format!("{i}.fquest")), b"").unwrap();
    }
    let list = scan(root.path()).unwrap();
    assert_eq!(list.len(), SHELF_LIMIT + 1);
    assert!(
        list.last()
            .unwrap()
            .title
            .contains(&SHELF_LIMIT.to_string())
    );
}

fn with_revision(revision: u8) -> Vec<u8> {
    let mut second = SAMPLE.to_vec();
    let n = u32::from_le_bytes(second[12..16].try_into().unwrap()) as usize;
    let meta = &mut second[24..24 + n];
    let pos = meta
        .windows(12)
        .position(|w| w == br#""revision":1"#)
        .unwrap();
    meta[pos + 11] = b'0' + revision;
    let checksum = crc32fast::hash(meta);
    second[16..20].copy_from_slice(&checksum.to_le_bytes());
    second
}

#[test]
fn duplicate_ids_are_blocked_and_revisions_do_not_share_slots() {
    let (root, a) = install();
    let mut g = a.start(1, 17).unwrap();
    let p = root.path().join("games/other.fquest");
    fs::write(&p, SAMPLE).unwrap();
    let both = scan(root.path()).unwrap();
    assert_eq!(both.len(), 2);
    for b in both {
        assert_eq!(b.status, Status::Invalid);
        assert!(b.start(2, 16).is_err());
    }
    fs::write(&p, with_revision(2)).unwrap();
    let list = scan(root.path()).unwrap();
    let second = list.iter().find(|b| b.revision == 2).unwrap();
    assert_eq!(second.status, Status::Fresh);
    let old = slot(root.path(), 1);
    second.start(2, 16).unwrap();
    assert_eq!(a.resume().unwrap().view.role.id, "singer");
    let foreign = fs::read_dir(root.path().join(".saves"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|p| p != &old)
        .unwrap();
    fs::copy(&old, foreign).unwrap();
    assert!(second.resume().is_err());
    fs::write(root.path().join("games/story.fquest"), with_revision(2)).unwrap();
    assert!(g.choose(0).is_err());
    assert_eq!(g.view.turn, 0);
}

#[test]
fn invalid_offsets_and_malformed_headers_never_advance_a_turn() {
    let (root, _) = install();
    let path = root.path().join("games/story.fquest");
    for offset in [0, 4, 6, 8, 12, 16, 23, 24] {
        let mut damaged = SAMPLE.to_vec();
        damaged[offset] ^= 0xff;
        fs::write(&path, damaged).unwrap();
        assert_eq!(scan(root.path()).unwrap()[0].status, Status::Invalid);
    }
    let n = u32::from_le_bytes(SAMPLE[12..16].try_into().unwrap()) as usize;
    let count = u32::from_le_bytes(SAMPLE[20..24].try_into().unwrap()) as usize;
    let mid = 24 + n + count / 2 * 48;
    for offset in [0, 2, 35, 39, 43] {
        let mut damaged = SAMPLE.to_vec();
        damaged[mid + offset] = 0xff;
        fs::write(&path, damaged).unwrap();
        let m = &scan(root.path()).unwrap()[0];
        assert_eq!(m.status, Status::Fresh);
        assert!(m.start(0, 123).is_err());
    }
    assert!(!root.path().join(".saves").exists());
}

#[test]
fn write_error_keeps_active_file_and_in_memory_step() {
    let (root, a) = install();
    let mut g = a.start(0, 17).unwrap();
    g.choose(2).unwrap();
    let active = slot(root.path(), 0);
    let previous = slot(root.path(), 1);
    let good = fs::read(&active).unwrap();
    fs::remove_file(&previous).unwrap();
    fs::create_dir(&previous).unwrap();
    assert!(g.choose(1).is_err());
    assert_eq!(g.view.turn, 1);
    assert!(g.view.roll.is_none());
    assert_eq!(fs::read(active).unwrap(), good);
    fs::remove_dir(previous).unwrap();
    g.choose(1).unwrap();
    assert_eq!(g.view.roll.as_ref().unwrap().dice, [2, 5]);
}

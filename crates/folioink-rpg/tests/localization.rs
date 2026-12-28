//! Language is an overlay on the public game view. Verify this also with the
//! previous packaging format, pending rolls and living-world event records.
use folioink_rpg::{Adventure, Game, MudMenu, scan};
use std::{fs, path::Path};

const MODULE: &[u8] = include_bytes!("fixtures/Вий — Чёрная книга.fquest");

fn install(path: &Path, raw: &[u8]) -> Adventure {
    let dir = path.join("games");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("story.fquest"), raw).unwrap();
    scan(path).unwrap().remove(0)
}

fn pick(g: &mut Game, label: &str) {
    let index = g
        .view
        .choices
        .iter()
        .position(|c| c.enabled && c.label.starts_with(label))
        .unwrap_or_else(|| panic!("missing {label}: {:?}", g.view.choices));
    g.choose(index).unwrap();
}

fn without_last_dictionaries(remove: usize) -> Vec<u8> {
    let n = |i| u32::from_le_bytes(MODULE[i..i + 4].try_into().unwrap()) as usize;
    let table = 24 + n(12);
    let count = n(20) - remove;
    let last = table + count * 48;
    assert_eq!(MODULE[last], 6);
    let mut old = MODULE[..last].to_vec();
    old.extend_from_slice(&MODULE[last + 48 * remove..n(last + 36)]);
    let len = old.len() as u32;
    old[8..12].copy_from_slice(&len.to_le_bytes());
    old[20..24].copy_from_slice(&(count as u32).to_le_bytes());
    for row in (table..last).step_by(48) {
        old[row + 36..row + 40]
            .copy_from_slice(&((n(row + 36) - 48 * remove) as u32).to_le_bytes());
    }
    old
}

#[test]
fn original_save_and_pending_roll_survive_upgrade_language_and_downgrade() {
    let dir = tempfile::tempdir().unwrap();
    let original = without_last_dictionaries(2);
    let story = install(dir.path(), &original);
    assert_eq!(story.translation(), None);
    let mut game = story.start(1, 2).unwrap();
    pick(&mut game, "Выслушать");
    pick(&mut game, "Нанять");
    for place in ["Конюшня", "Камыши"] {
        game.mud_menu(MudMenu::Map).unwrap();
        pick(&mut game, place);
    }
    let roll = game.view.roll.as_ref().unwrap().clone();
    let russian = game.view.mud.clone();
    let bilingual = without_last_dictionaries(1);
    let mut legacy = install(dir.path(), &bilingual);
    assert_eq!(legacy.translations(), &["en"]);
    legacy.set_language("kk").unwrap();
    assert_eq!(legacy.title, "Вий. Чёрная книга");
    assert_eq!(legacy.resume().unwrap().view.roll.unwrap().dice, roll.dice);
    let mut en = install(dir.path(), MODULE);
    assert_eq!(en.translations(), &["en", "kk"]);
    en.set_language("kk").unwrap();
    assert_eq!(en.title, "Вий. Қара кітап");
    assert_eq!(en.roles().unwrap()[1].label, "Сечь казағы");
    en.prefer_language(Some("kk")).unwrap();
    assert_eq!(install(dir.path(), MODULE).preferred_language(), Some("kk"));
    assert_eq!(en.translation(), Some("en"));
    assert_eq!(en.status, game.status());
    en.set_language("en").unwrap();
    assert_eq!(en.title, "Viy. The Black Book");
    assert_eq!(en.roles().unwrap()[1].label, "Cossack");
    let mut resumed = en.resume().unwrap();
    check_english(&resumed);
    assert_eq!(resumed.view.roll.as_ref().unwrap().dice, roll.dice);
    resumed.set_language("kk").unwrap();
    assert_eq!(resumed.view.roll.as_ref().unwrap().dice, roll.dice);
    assert_eq!(resumed.view.turn, game.view.turn);
    resumed.set_language("ru").unwrap();
    assert_eq!(resumed.view.roll.as_ref().unwrap(), &roll);
    assert_eq!(resumed.view.mud, russian);
    resumed.set_language("en").unwrap();
    resumed.advance().unwrap();
    check_english(&resumed);
    pick(&mut resumed, "Select target");
    check_english(&resumed);
    assert_eq!(
        install(dir.path(), &bilingual).resume().unwrap().view.turn,
        game.view.turn
    );
    let saved = install(dir.path(), &original).resume().unwrap();
    assert!(saved.view.roll.is_none());
    assert_eq!(saved.view.turn, game.view.turn);
    assert_eq!(saved.view.mud, russian);
}

fn check_english(g: &Game) {
    let v = &g.view;
    let text = format!(
        "{} {} {} {:?} {:?} {:?} {:?} {:?} {:?}",
        v.title, v.text, v.phase, v.role, v.skills, v.items, v.roll, v.mud, v.choices
    );
    if let Some(i) = text.find(|c: char| ('\u{0400}'..='\u{04FF}').contains(&c)) {
        panic!(
            "untranslated {:?} at {}: {}",
            v.title,
            v.turn,
            text[i..].chars().take(220).collect::<String>()
        );
    }
}

#[test]
fn language_changes_neither_quests_nor_journal() {
    let dir = tempfile::tempdir().unwrap();
    let mut story = install(dir.path(), MODULE);
    story.set_language("en").unwrap();
    let mut game = story.start(0, 1).unwrap();
    check_english(&game);
    pick(&mut game, "Hear the Captain");
    check_english(&game);
    assert_eq!(
        game.view.mud.as_ref().unwrap().objective.as_deref(),
        Some("Graveyard")
    );
    game.mud_menu(MudMenu::Journal).unwrap();
    pick(&mut game, "Notebook");
    pick(&mut game, "Rumours");
    check_english(&game);
    let snapshot = game.view.choices.clone();
    game.set_language("ru").unwrap();
    assert_eq!(game.view.title, "Слухи и мысли");
    game.set_language("en").unwrap();
    assert_eq!(game.view.choices, snapshot);
    assert_eq!(game.view.turn, 1);
    story.prefer_language(Some("en")).unwrap();
    assert_eq!(
        scan(dir.path()).unwrap()[0].preferred_language(),
        Some("en")
    );
    story.prefer_language(None).unwrap();
    assert_eq!(story.preferred_language(), None);
    assert_eq!(story.resume().unwrap().view.turn, 1);
}

#[test]
fn damaged_translation_leaves_original_content_and_save_playable() {
    let dir = tempfile::tempdir().unwrap();
    install(dir.path(), MODULE).start(0, 1).unwrap();
    let mut bytes = MODULE.to_vec();
    *bytes.last_mut().unwrap() ^= 1;
    let mut story = install(dir.path(), &bytes);
    assert!(story.set_language("kk").is_err());
    story.set_language("en").unwrap();
    assert_eq!(story.title, "Viy. The Black Book");
    story.set_language("ru").unwrap();
    assert_eq!(story.resume().unwrap().view.title, "Двор сотника");
}

#[test]
fn english_adventure_exploration() {
    let dir = tempfile::tempdir().unwrap();
    let mut story = install(dir.path(), MODULE);
    story.set_language("en").unwrap();
    let cases = 24;
    for seed in 1..=cases {
        let mut game = story.start(seed as usize % 3, seed).unwrap();
        let mut rng = seed;
        for _ in 0..64 {
            check_english(&game);
            if game.view.roll.is_some() {
                game.advance().unwrap();
                continue;
            }
            if game.view.ending {
                break;
            }
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let cmds: Vec<_> = game
                .view
                .choices
                .iter()
                .enumerate()
                .filter(|(_, c)| c.enabled)
                .map(|(i, _)| i)
                .collect();
            if cmds.is_empty() || rng % 10 == 0 {
                let _ = game.mud_back().unwrap();
                continue;
            }
            if rng % 10 < 4 && game.view.mud.as_ref().unwrap().battle.is_none() {
                let menu = [
                    MudMenu::Room,
                    MudMenu::Journal,
                    MudMenu::Map,
                    MudMenu::Bag,
                    MudMenu::Travel,
                    MudMenu::Talk,
                    MudMenu::Trade,
                ][(rng >> 8) as usize % 7];
                game.mud_menu(menu).unwrap();
                continue;
            }
            game.choose(cmds[(rng >> 8) as usize % cmds.len()]).unwrap();
        }
    }
}

#[test]
fn monolingual_stories_and_partial_translations_keep_author_prose_intact() {
    use folioink_rpg::workshop::Draft;
    let dir = tempfile::tempdir().unwrap();
    let mut draft = Draft::new(true);
    draft.data["world"]["rooms"][0]["text"] = "День у реки. Доверие открывает двери.".into();
    draft.data["world"]["rooms"][0]["title"] = "Сила".into();
    draft.data["title"] = "Карта".into();
    draft.data["roles"][0]["story"] = "Книга. Карта. Отдых.".into();
    for partial in [false, true] {
        if partial {
            draft.words.insert("Карта".into(), "Atlas".into());
            draft.words.insert("Берег".into(), "Shore".into());
        }
        let trial = draft.stage(dir.path()).unwrap();
        let mut entry = trial.adventure().clone();
        entry.set_language("en").unwrap();
        assert_eq!(entry.title, if partial { "Atlas" } else { "Карта" });
        let game = entry.start(0, 1).unwrap();
        assert_eq!(game.view.title, "Сила");
        assert_eq!(game.view.text, "День у реки. Доверие открывает двери.");
        assert_eq!(game.view.role.story, "Книга. Карта. Отдых.");
        assert!(game.view.choices.iter().any(|c| c.label == "Wait an hour"));
    }
}

#[test]
fn russian_overlay_on_an_english_story() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = folioink_rpg::workshop::Draft::new(false);
    draft.words.insert("Riverbank".into(), "Берег".into());
    draft
        .words
        .insert("Night Crossing".into(), "Ночная переправа".into());
    let trial = draft.stage(dir.path()).unwrap();
    let mut entry = trial.adventure().clone();
    entry.preview_language("ru").unwrap();
    assert_eq!(entry.title, "Ночная переправа");
    entry.set_language("ru").unwrap();
    let mut game = entry.start(0, 2).unwrap();
    assert_eq!(game.view.title, "Берег");
    game.set_language("en").unwrap();
    assert_eq!(game.view.title, "Riverbank");
    assert!(game.view.choices.iter().any(|c| c.label == "Wait an hour"));
    assert_eq!(game.view.turn, 0);
}

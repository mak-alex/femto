//! Black-box tests on the packed game, using only buttons a player can see.
use folioink_rpg::{Adventure, Game, MudMenu, Status, scan};
use std::fs;
use tempfile::TempDir;

const MODULE: &[u8] = include_bytes!("fixtures/Вий — Чёрная книга.fquest");

fn module(raw: &[u8]) -> (TempDir, Adventure) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("games");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("world.fquest"), raw).unwrap();
    let a = scan(temp.path()).unwrap().remove(0);
    assert_eq!(a.status, Status::Fresh);
    (temp, a)
}
fn pick(g: &mut Game, prefix: &str) {
    let i = g
        .view
        .choices
        .iter()
        .position(|c| c.enabled && c.label.starts_with(prefix))
        .unwrap_or_else(|| panic!("{prefix} missing in {}: {:?}", g.view.title, g.view.choices));
    g.choose(i).unwrap();
}
fn go(g: &mut Game, path: &[&str]) {
    for dest in path {
        g.mud_menu(MudMenu::Travel).unwrap();
        pick(g, dest)
    }
}
fn contains(g: &Game, label: &str) -> bool {
    g.view
        .choices
        .iter()
        .any(|c| c.enabled && c.label.starts_with(label))
}

#[test]
fn competing_goals_change_what_people_do_without_the_player() {
    let (_tmp, a) = module(MODULE);
    for help in [false, true] {
        let mut g = a.start(0, 1).unwrap();
        pick(&mut g, "Выслушать");
        go(&mut g, &["Торговые", "Кузня"]);
        if help {
            pick(&mut g, "Кузнец");
            pick(&mut g, "Помочь");
            pick(&mut g, "Кузнец");
            assert!(!contains(&g, "Помочь"));
            pick(&mut g, "О человеке");
            assert!(g.view.text.contains("+1"));
        } else {
            pick(&mut g, "Ждать час");
        }
        go(&mut g, &["Торговые", "Двор", "Старая ц"]);
        pick(&mut g, "Ждать до с");
        assert_eq!(g.view.turn, 12);
        assert_eq!(g.view.mud.as_ref().unwrap().room, "Старая церковь");
        let mut g = a.resume().unwrap();
        g.mud_menu(MudMenu::Journal).unwrap();
        pick(&mut g, "Записная");
        assert_eq!(contains(&g, "Связка"), !help);
        assert_eq!(contains(&g, "Угощение"), help);
        pick(&mut g, "Кто за меня");
        pick(&mut g, "Ярмарка");
        assert!(g.view.text.contains(if help { "+1" } else { "+0" }));
        assert_eq!(contains(&g, "Кузнец"), help);
        g.mud_back().unwrap();
        g.mud_back().unwrap();
        pick(&mut g, "Слухи и мысли");
        for title in ["Левко прячет", "Мария несёт", "Мак за гроши"]
        {
            assert_eq!(contains(&g, title), help)
        }
        for title in ["Ключи для сотника", "Люди с ключами", "Долг за свечи"]
        {
            assert_eq!(contains(&g, title), !help)
        }
        let log = g.view.choices.clone();
        pick(&mut g, "Подозрение");
        assert!(g.view.text.contains("/9"));
        g.mud_back().unwrap();
        assert_eq!(log, g.view.choices);
        assert_eq!(g.view.turn, 12);
        go(&mut g, &["Двор", "Торговые", "Шинок"]);
        g.mud_menu(MudMenu::Trade).unwrap();
        pick(&mut g, "Шинкарка");
        assert_eq!(contains(&g, "Мак"), help);
    }
}

#[test]
fn three_different_secrets_and_clue_sites_are_visible_from_the_first_turn() {
    let (_tmp, a) = module(MODULE);
    let mut openings = std::collections::BTreeSet::new();
    let mut locations = std::collections::BTreeSet::new();
    for seed in 1..=24 {
        let mut g = a.start(0, seed).unwrap();
        openings.insert(g.view.text.clone());
        pick(&mut g, "Выслушать");
        let clue = g.view.mud.as_ref().unwrap().objective.clone().unwrap();
        assert!(g.view.text.contains(&clue));
        locations.insert(clue);
        let before = g.view.mud.clone();
        pick(&mut g, "Записная");
        assert!(!contains(&g, "Показания"));
        let mut restored = a.resume().unwrap();
        assert_eq!(restored.view.mud, before);
        go(&mut restored, &["Старая ц"]);
        pick(&mut restored, "Ждать до с");
        assert!(!contains(&restored, "Обвести"));
        assert!(!contains(&restored, "Отчитать на"));
    }
    assert_eq!(openings.len(), 3);
    assert_eq!(locations.len(), 3);
}

#[test]
fn theft_moves_the_evidence_and_the_notebook_tracks_it() {
    let (_tmp, a) = module(MODULE);
    let mut g = a.start(0, 4055616904).unwrap();
    pick(&mut g, "Выслушать");
    for _ in 1..8 {
        pick(&mut g, "Ждать час");
    }
    let mut g = a.resume().unwrap();
    assert!(g.view.text.contains("повитухе"));
    assert!(
        g.view
            .mud
            .as_ref()
            .unwrap()
            .objective_text
            .as_ref()
            .unwrap()
            .contains("жернов")
    );
    go(&mut g, &["Старая ц", "Погост", "Хата"]);
    pick(&mut g, "Заглянуть под жернов");
    pick(&mut g, "Записная книжка");
    assert!(contains(&g, "Клочок"));
    assert!(contains(&g, "Первая ночь"));
}

#[test]
fn changing_only_the_accusation_changes_the_ending() {
    let (_tmp, a) = module(MODULE);
    for (verdict, expected) in [
        ("Назвать сотника", "scapegoat"),
        ("Назвать дьяка", "expose_scripture"),
    ] {
        let mut g = a.start(0, 1).unwrap();
        pick(&mut g, "Выслушать");
        go(&mut g, &["Старая ц", "Погост"]);
        pick(&mut g, "Разрыть");
        go(&mut g, &["Старая ц"]);
        pick(&mut g, "Ждать до с");
        pick(&mut g, "Обвести");
        go(&mut g, &["Двор", "Торговые", "Кузня"]);
        for action in ["Кузнец", "Помочь", "Кузнец", "Попросить об"] {
            pick(&mut g, action)
        }
        go(&mut g, &["Торговые", "Двор", "Старая ц"]);
        for action in ["Ждать до р", "Ждать до с", "Подставить"] {
            pick(&mut g, action)
        }
        go(&mut g, &["Колоко", "Дьячк"]);
        pick(&mut g, "Проверить показания");
        pick(&mut g, "Записная");
        pick(&mut g, "Последняя улика");
        assert!(g.view.text.contains("дьяка"));
        go(&mut g, &["Колоко", "Старая ц"]);
        for action in ["Ждать до р", "Ждать до с", verdict] {
            pick(&mut g, action)
        }
        let g = a.resume().unwrap();
        assert!(g.view.ending);
        assert_eq!(g.scene_id(), expected);
        assert!(g.view.choices.is_empty());
        assert!(g.view.mud.as_ref().unwrap().objective.is_none());
    }
}

#[test]
fn a_passive_voice_survives_resume_only_for_the_current_hour() {
    let (_tmp, a) = module(MODULE);
    for (seed, score, text) in [(1, 9, "Безмолвные"), (2, 8, "Деньги как деньги")]
    {
        let mut g = a.start(0, seed).unwrap();
        assert!(g.view.mud.as_ref().unwrap().voice.is_none());
        pick(&mut g, "Выслушать");
        let line = g.view.mud.as_ref().unwrap().voice.clone().unwrap();
        assert_eq!((line.score, line.dc), (score, 9));
        assert!(line.text.starts_with(text));
        let mut g = a.resume().unwrap();
        assert_eq!(g.view.mud.as_ref().unwrap().voice.as_ref(), Some(&line));
        pick(&mut g, "Пан сотник");
        assert_eq!(contains(&g, "Зачем нас трое"), score >= 9);
        g.mud_menu(MudMenu::Room).unwrap();
        pick(&mut g, "Ждать час");
        assert!(g.view.mud.as_ref().unwrap().voice.is_none());
        pick(&mut g, "Записная");
        pick(&mut g, "Слухи");
        pick(&mut g, "Подозрение");
        assert!(g.view.text.ends_with(&line.text));
    }
}

#[test]
fn compiler_reproduces_the_fixture_and_checks_bad_social_links_before_play() {
    use std::process::Command;
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("source.json");
    let dest = tmp.path().join("module.fquest");
    let run = Command::new("python3")
        .args(["-B", "examples/viy-v3/build.py"])
        .arg(&dest)
        .arg("--json")
        .arg(&src)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(fs::read(&dest).unwrap(), MODULE);
    let good: serde_json::Value = serde_json::from_slice(&fs::read(&src).unwrap()).unwrap();
    for key in ["decks", "people", "gates", "rules"] {
        let mut bad = good.clone();
        let field = &mut bad["world"]["living"][key];
        match key {
            "decks" => field[0][0]["requires"] = serde_json::json!(["oathbound"]),
            "people" => field["groom"]["faction"] = serde_json::json!("unknown"),
            "gates" => field["endorse"]["influence"] = serde_json::json!(["unknown", 1]),
            _ => field[0]["observer"] = serde_json::json!(["unknown", 1]),
        }
        fs::write(&src, serde_json::to_vec(&bad).unwrap()).unwrap();
        let proc = Command::new("python3")
            .args(["-B", "pack.py"])
            .arg(&src)
            .arg(&dest)
            .output()
            .unwrap();
        if proc.status.success() {
            let (temp, a) = module(&fs::read(&dest).unwrap());
            assert!(a.start(0, 1).is_err(), "{key}");
            assert!(!temp.path().join(".saves").exists());
        }
    }
}

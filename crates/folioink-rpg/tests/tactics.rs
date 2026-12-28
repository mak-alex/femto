//! Pack a miniature v3 scenario. All assertions use the same public API
//! as the reader, including saves while a skill check is still on screen.
use folioink_rpg::{Adventure, Game, MudMenu, MudView, scan};
use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

fn scenario() -> Value {
    json!({
        "format":3,"revision":1,"id":"ford","title":"Переправа","author":"Мельник",
        "name":"Гость","blurb":"Свидание с разбойником","skills":["Сила","Шаг","Речь"],
        "cover":"ford","start":"ford","items":{},
        "roles":[{"id":"visitor","label":"Путник","story":"С дороги.","hint":"Знает лес","icon":"eye",
            "values":[6,6,6],"hp":70,"gold":9}],
        "world":{
            "rooms":[{"id":"ford","title":"Брод","text":"Студено.","rest":true,"exits":[],"actions":[
                {"id":"hire","label":"Позвать стража","success":{"flags":["ally"],"xp":6,"text":"Он пришёл."}},
                {"id":"steal","label":"Стащить перстень","success":{"flags":["stolen"],"gain":{"seal":1},"text":"Украден."}},
                {"id":"report","label":"Сдать пленника","requires":["captured"],"success":{"text":"Взяли."}},
                {"id":"truce","label":"Раскрыть ладони","requires":["truce"],"success":{"text":"Мир."}}
            ]}],
            "items":[{"id":"herb","label":"Трава","text":"Горькая.","heal":4,"price":1,"count":1},
                     {"id":"seal","label":"Перстень","text":"С гербом.","price":0}],
            "enemies":[{"id":"thief","name":"Лихой","text":"С кистенём.","room":"ford","hp":12,"attack":2,"speed":0,
                "dc":2,"style":"guard","gold":3,"xp":3,"loot":{"seal":1}}],
            "tactics":{
                "flags":["truce","captured"],
                "companions":[{"name":"Фома","job":"guard","hp":20,"power":2,"speed":3,"after":"ally"}],
                "opponents":{"thief":{"weak":"steel","negotiate":true,"morale":2,"stolen":"stolen","distract":"steal"}}
            },
            "endings":[{"id":"death","title":"Смерть","text":"Темно."},{"id":"late","title":"Поздно","text":"Ночь."}],
            "limit":100,"death":"death","timeout":"late"
        }
    })
}

fn install(module: Value) -> (TempDir, Adventure) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let src = dir.join("story.json");
    fs::write(&src, serde_json::to_vec(&module).unwrap()).unwrap();
    fs::create_dir(dir.join("art")).unwrap();
    fs::copy("examples/viy-mud/art/pier.pbm", dir.join("art/ford.pbm")).unwrap();
    let output = Command::new("python3")
        .args(["-B", "pack.py"])
        .arg(src)
        .arg(dir.join("games/story.fquest"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let book = scan(dir).unwrap().remove(0);
    (tmp, book)
}

fn choose(g: &mut Game, name: &str) {
    let i = g
        .view
        .choices
        .iter()
        .position(|c| c.label.starts_with(name) && c.enabled)
        .unwrap_or_else(|| panic!("Missing {name} in {} {:?}", g.view.title, g.view.choices));
    g.choose(i).unwrap();
}
fn step(g: &mut Game, name: &str) {
    choose(g, name);
    if g.view.roll.is_some() {
        g.advance().unwrap();
    }
}
fn mud(g: &Game) -> &MudView {
    g.view.mud.as_deref().unwrap()
}
fn visible(g: &Game, name: &str) -> bool {
    g.view
        .choices
        .iter()
        .any(|c| c.label.starts_with(name) && c.enabled)
}
fn engage(g: &mut Game) {
    step(g, "Лихой");
    step(g, "Бросить инициативу");
}

#[test]
fn tactical_target_is_free_and_recovery_resumes_the_same_round() {
    let mut m = scenario();
    m["world"]["enemies"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"second","name":"Звонарь","text":"С колоколом.",
            "room":"ford","hp":19,"dc":3,"attack":1,"speed":9,"style":"quick"}));
    let (_dir, a) = install(m);
    let mut g = a.start(0, 11).unwrap();
    engage(&mut g);
    assert_eq!(g.view.choices.len(), 4);
    assert_eq!(mud(&g).battle.as_ref().unwrap().name, "Лихой");
    step(&mut g, "Выбрать цель");
    assert!(g.view.text.contains("Порядок хода"));
    step(&mut g, "Звонарь");
    assert_eq!(g.view.turn, 1);
    assert_eq!(mud(&g).battle.as_ref().unwrap().name, "Звонарь");
    choose(&mut g, "Быстрый");
    assert!(g.view.roll.as_ref().unwrap().success);
    let mut reloaded = a.resume().unwrap();
    assert_eq!(reloaded.view.roll, g.view.roll);
    assert_eq!(mud(&g), mud(&reloaded));
    reloaded.advance().unwrap();
    assert_eq!(reloaded.view.turn, 2);
    let foe = mud(&reloaded).battle.as_ref().unwrap();
    assert_eq!(foe.name, "Звонарь");
    assert_eq!(foe.round, 2);
    assert!(foe.hp < 19);
    assert!(reloaded.view.text.contains("Силы 5/6"));
    step(&mut reloaded, "Выбрать цель");
    assert!(
        reloaded
            .view
            .choices
            .iter()
            .any(|c| c.label == "Лихой" && c.hint.starts_with("12 ОЗ"))
    );
}

#[test]
fn nonlethal_outcomes_affect_the_world_and_do_not_drop_loot() {
    let (_dir, a) = install(scenario());
    for (decision, unlocks, gold, rep) in [
        ("Предложить мир", "Раскрыть ладони", 9, 1),
        ("Взять в плен", "Сдать пленника", 9, 0),
        ("Сдаться", "", 4, -1),
    ] {
        let mut g = a.start(0, 14).unwrap();
        engage(&mut g);
        step(&mut g, "Тактика");
        step(&mut g, decision);
        let g = a.resume().unwrap();
        assert!(mud(&g).battle.is_none());
        assert_eq!(g.view.gold, gold);
        assert_eq!(mud(&g).reputation, rep);
        assert!(!visible(&g, "Лихой"));
        assert!(!g.view.items.iter().any(|(n, _)| n == "Перстень"));
        if !unlocks.is_empty() {
            assert!(visible(&g, unlocks))
        }
    }
}

#[test]
fn training_consumes_its_own_budget_and_companion_blocks_hits() {
    let (_dir, a) = install(scenario());
    let mut g = a.start(0, 7).unwrap();
    step(&mut g, "Позвать стража");
    assert_eq!(g.view.points, 2);
    for _ in 0..2 {
        step(&mut g, "Отряд");
        assert!(g.view.text.contains("Фома"));
        step(&mut g, "Освоить");
        step(&mut g, "Стойкость");
    }
    assert_eq!(g.view.points, 2);
    let mut g = a.resume().unwrap();
    step(&mut g, "Отряд");
    step(&mut g, "Освоить");
    assert!(!visible(&g, "Стойкость"));
    assert!(!visible(&g, "Фехтование"));
    g.mud_menu(MudMenu::Room).unwrap();
    let hp = g.view.hp;
    engage(&mut g);
    step(&mut g, "Защита");
    step(&mut g, "Быстрый");
    assert_eq!(g.view.hp, hp);
    assert!(mud(&g).log.iter().any(|line| line.contains("Фома")));
}

#[test]
fn close_ranks_recover_from_wounds_and_medicine_consumes_a_round() {
    let mut m = scenario();
    m["world"]["tactics"]["terrain"] = json!({"ford":"heights"});
    m["world"]["tactics"]["opponents"]["thief"]["ranged"] = true.into();
    m["world"]["tactics"]["opponents"]["thief"]["morale"] = 12.into();
    m["world"]["enemies"][0]["attack"] = 7.into();
    let (_dir, a) = install(m);
    let mut g = a.start(0, 11).unwrap();
    engage(&mut g);
    assert!(g.view.text.contains("Далеко"));
    assert!(visible(&g, "Прицельный"));
    step(&mut g, "Тактика");
    step(&mut g, "Сблизиться");
    assert!(g.view.text.contains("Рана"));
    assert!(g.view.text.contains("Рядом"));
    assert!(visible(&g, "Быстрый"));
    g.mud_menu(MudMenu::Bag).unwrap();
    step(&mut g, "Трава");
    step(&mut g, "Использовать");
    assert_eq!(mud(&g).battle.as_ref().unwrap().round, 3);
    step(&mut g, "Тактика");
    step(&mut g, "Перевязка");
    step(&mut g, "Тактика");
    step(&mut g, "Сдаться");
    step(&mut g, "Отдохнуть");
    step(&mut g, "Отряд");
    assert!(!g.view.text.contains("Рана"));
    assert!(g.view.text.contains("Силы 6/6 · Страх 0/6"));
}

#[test]
fn leaving_a_fight_preserves_the_initiative_and_spent_special() {
    let mut m = scenario();
    m["world"]["enemies"][0]["hp"] = 24.into();
    let (_dir, a) = install(m);
    let mut g = a.start(0, 4).unwrap();
    engage(&mut g);
    step(&mut g, "Заклятие");
    let previous = mud(&g).battle.clone().unwrap();
    assert!(visible(&g, "Тяжёлый"));
    step(&mut g, "Тактика");
    step(&mut g, "Отступить");
    let mut g = a.resume().unwrap();
    step(&mut g, "Лихой");
    choose(&mut g, "Продолжить бой");
    assert!(g.view.roll.is_none());
    assert_eq!(mud(&g).battle.as_ref().unwrap().hp, previous.hp);
    assert!(visible(&g, "Тяжёлый"));
}

#[test]
fn stolen_relic_is_not_duplicated_after_a_victory() {
    let (_dir, a) = install(scenario());
    let mut g = a.start(0, 26).unwrap();
    step(&mut g, "Стащить");
    assert!(!visible(&g, "Лихой"));
    step(&mut g, "Ждать до сумерек");
    engage(&mut g);
    for _ in 0..2 {
        step(&mut g, "Тактика");
        step(&mut g, "Тяжёлый");
    }
    assert!(mud(&g).battle.is_none());
    assert_eq!(g.view.gold, 12);
    assert!(!visible(&g, "Лихой"));
    assert!(g.view.items.contains(&("Перстень".into(), 1)));
}

#[test]
fn invalid_combat_references_are_rejected_before_writing_a_save() {
    let mut m = scenario();
    m["world"]["tactics"]["companions"][0]["after"] = "missing".into();
    let (_dir, a) = install(m);
    assert!(a.start(0, 1).is_err());
}

#[test]
fn black_book_campaign_plays_one_hundred_reproducible_skirmishes() {
    // A spreading multiplier avoids testing just neighbouring PRNG states.
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join("games")).unwrap();
    fs::copy(
        "tests/fixtures/Вий — Чёрная книга.fquest",
        tmp.path().join("games/viy.fquest"),
    )
    .unwrap();
    let a = scan(tmp.path()).unwrap().remove(0);
    let mut ambush = 0;
    let mut fallen = 0;
    for seed in 1u32..=100 {
        let mut g = a.start(1, seed.wrapping_mul(2654435761)).unwrap();
        step(&mut g, "Выслушать");
        step(&mut g, "Нанять");
        g.mud_menu(MudMenu::Travel).unwrap();
        step(&mut g, "Конюш");
        g.mud_menu(MudMenu::Travel).unwrap();
        step(&mut g, "Камыш");
        if mud(&g).battle.is_some() {
            ambush += 1;
            assert!(visible(&g, "Выбрать цель"));
        } else {
            step(&mut g, "Болотница");
            step(&mut g, "Бросить инициативу");
        }
        let mut turns = 0;
        while mud(&g).battle.is_some() {
            turns += 1;
            assert!(turns < 50, "Unfinished battle at seed {seed}");
            let choice = if visible(&g, "Сокрушение") {
                "Сокрушение"
            } else if visible(&g, "Быстрый") {
                "Быстрый"
            } else {
                "Защита"
            };
            choose(&mut g, choice);
            let reloaded = a.resume().unwrap();
            assert_eq!(mud(&g), mud(&reloaded));
            assert_eq!(g.view.roll, reloaded.view.roll);
            g = reloaded;
            if g.view.roll.is_some() {
                g.advance().unwrap();
            }
        }
        if g.view.ending {
            fallen += 1;
        }
    }
    eprintln!("100 Black Book fights at the reeds, {ambush} patrols, {fallen} early endings");
    assert!(ambush > 0 && ambush < 100);
}

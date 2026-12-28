use folioink_rpg::{Adventure, Game, MudMenu as Menu, Status, scan};
use std::fs;
use tempfile::{TempDir, tempdir};

const WORLD: &[u8] = include_bytes!("fixtures/Вий — Три ночи.fquest");

fn install(raw: &[u8]) -> (TempDir, Adventure) {
    let root = tempdir().unwrap();
    let games = root.path().join("games");
    fs::create_dir(&games).unwrap();
    fs::write(games.join("world.fquest"), raw).unwrap();
    let mut list = scan(root.path()).unwrap();
    assert_eq!(list.len(), 1);
    let game = list.remove(0);
    assert_eq!(game.status, Status::Fresh, "{}", game.blurb);
    assert!(game.is_mud());
    (root, game)
}
fn select(g: &mut Game, label: &str) {
    let i = g
        .view
        .choices
        .iter()
        .position(|c| c.label.split(" · ").next() == Some(label) && c.enabled)
        .unwrap_or_else(|| panic!("No {label} at {} / {:?}", g.view.title, g.view.choices));
    g.choose(i).unwrap();
}
fn go(g: &mut Game, name: &str) {
    g.mud_menu(Menu::Travel).unwrap();
    select(g, name);
}
#[test]
fn first_night() {
    let (_root, a) = install(WORLD);
    let mut g = a.start_if_empty(0, 1).unwrap();
    assert_eq!(g.scene_id(), "yard");
    select(&mut g, "Выслушать сотника");
    go(&mut g, "Старая церковь");
    assert!(
        g.view
            .choices
            .iter()
            .any(|c| c.label == "Обвести гроб мелом" && !c.enabled)
    );
    select(&mut g, "Ждать до сумерек");
    assert_eq!(g.view.turn, 12);
    select(&mut g, "Обвести гроб мелом");
    assert_eq!(g.view.turn, 13);
    assert_eq!(g.view.xp, 2);
    let g = a.resume().unwrap();
    assert_eq!(g.view.turn, 13);
    assert!(
        g.view
            .choices
            .iter()
            .any(|c| c.label == "Подставить плечо" && !c.enabled)
    );
}

fn disabled(g: &mut Game, label: &str) {
    let i = g
        .view
        .choices
        .iter()
        .position(|c| c.label == label && !c.enabled)
        .unwrap_or_else(|| panic!("No disabled {label} at {:?}", g.view.choices));
    let turn = g.view.turn;
    assert!(g.choose(i).is_err());
    assert_eq!(turn, g.view.turn);
}

#[test]
fn three_nights_level_and_restore_final_roll() {
    let (_root, a) = install(WORLD);
    let mut endings = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let mut g = a.start(0, seed * 45_901).unwrap();
        select(&mut g, "Выслушать сотника");
        assert!(g.view.mud.as_ref().unwrap().objective_text.is_some());
        go(&mut g, "Старая церковь");
        select(&mut g, "Ждать до сумерек");
        assert!(g.view.mud.as_ref().unwrap().message.starts_with("Вечерня"));
        select(&mut g, "Обвести гроб мелом");
        disabled(&mut g, "Подставить плечо");
        select(&mut g, "Ждать до рассвета");
        select(&mut g, "Ждать до сумерек");
        assert_eq!(g.view.turn, 36);
        select(&mut g, "Подставить плечо");
        assert_eq!(
            (g.view.level, g.view.points, g.view.hp, g.view.max_hp),
            (2, 1, 9, 13)
        );
        g.raise(2).unwrap();
        assert_eq!(g.view.values[2], 6);
        assert!(g.raise(2).is_err());
        assert_eq!(g.view.turn, 37);
        select(&mut g, "Ждать до рассвета");
        select(&mut g, "Ждать до сумерек");
        select(&mut g, "Зажмуриться");
        let roll = g.view.roll.as_ref().unwrap().clone();
        assert_eq!(g.status(), Status::Playing(61));
        assert!(g.mud_menu(Menu::Room).is_err());
        assert!(g.choose(0).is_err());
        let mut resumed = a.resume().unwrap();
        assert_eq!(resumed.view.roll.as_ref(), Some(&roll));
        resumed.advance().unwrap();
        assert_eq!(resumed.status(), Status::Finished(61));
        assert_eq!(
            resumed.scene_id(),
            if roll.success { "blessed" } else { "gaze" }
        );
        assert!(resumed.view.choices.is_empty());
        assert!(resumed.choose(0).is_err());
        endings.insert(resumed.scene_id().to_owned());
        if endings.len() == 2 {
            break;
        }
    }
    assert_eq!(endings.len(), 2);
}

#[test]
fn menus_are_free_dialogue_stock_and_gear_are_persistent() {
    let (_root, a) = install(WORLD);
    let mut g = a.start(0, 2).unwrap();
    for menu in [
        Menu::Map,
        Menu::Bag,
        Menu::Talk,
        Menu::Trade,
        Menu::Journal,
        Menu::Travel,
    ] {
        g.mud_menu(menu).unwrap();
        assert!(g.mud_back().unwrap());
        assert!(!g.mud_back().unwrap());
    }
    // Menus didn't write to the card, so the original generation is current.
    assert_eq!(g.view.turn, 0);
    select(&mut g, "Выслушать сотника");
    go(&mut g, "Торговые ряды");
    select(&mut g, "Одарка");
    disabled(&mut g, "Почём третья свечка?");
    select(&mut g, "Чем спасаются от ведьм?");
    assert!(g.mud_back().unwrap());
    assert!(!g.mud_back().unwrap());
    let mut g = a.resume().unwrap();
    select(&mut g, "Одарка");
    assert!(
        !g.view
            .choices
            .iter()
            .any(|c| c.label == "Чем спасаются от ведьм?")
    );
    g.mud_back().unwrap();
    select(&mut g, "Торговать");
    select(&mut g, "Настойка");
    select(&mut g, "Настойка");
    disabled(&mut g, "Настойка");
    assert_eq!(g.view.gold, 2);
    select(&mut g, "Продать");
    disabled(&mut g, "Посох");
    select(&mut g, "Настойка");
    assert_eq!(g.view.gold, 3);
    g.mud_menu(Menu::Bag).unwrap();
    select(&mut g, "Посох");
    select(&mut g, "Снять");
    g.mud_menu(Menu::Room).unwrap();
    select(&mut g, "Торговать");
    select(&mut g, "Продать");
    select(&mut g, "Посох");
    let mut g = a.resume().unwrap();
    assert_eq!(g.view.gold, 4);
    assert!(g.view.mud.as_ref().unwrap().weapon.is_none());
    assert_eq!(g.view.turn, 8);
    g.mud_menu(Menu::Room).unwrap();
    select(&mut g, "Торговать");
    select(&mut g, "Настойка");
    assert_eq!(g.view.gold, 1);
    disabled(&mut g, "Настойка");
}

// Independently assembled tiny module. No authoring tools or campaign-specific
// assumptions in the mechanics tests.
use serde_json::{Value, json};
fn pack(world: &Value) -> Vec<u8> {
    let raw = serde_json::to_vec(world).unwrap();
    let crc = crc32fast::hash(&raw);
    let meta = serde_json::to_vec(&json!({
        "format":2,"revision":1,"id":"sample","title":"Лес","author":"Автор","name":"Герой",
        "blurb":"Лесная тропа","skills":["Сила","Шаг","Ум"],"items":{},"cover":"cover",
        "roles":[{"id":"scout","icon":"eye","label":"Разведчик","hint":"Знает тропы",
            "story":"Дорога домой.","hp":25,"gold":3,"values":[4,6,0]}],
        "start":"a","world_crc":crc
    }))
    .unwrap();
    let start = (24 + meta.len() + 48) as u32;
    let mut out = b"FQST\x02\0\x02\0".to_vec();
    for n in [
        start + raw.len() as u32,
        meta.len() as u32,
        crc32fast::hash(&meta),
        1,
    ] {
        out.extend(n.to_le_bytes());
    }
    out.extend(meta);
    out.extend(b"\x03\0\0\0world");
    out.resize(start as usize - 12, 0);
    for n in [start, raw.len() as u32, crc] {
        out.extend(n.to_le_bytes());
    }
    out.extend(raw);
    out
}
fn forest() -> Value {
    json!({
        "limit":72,"death":"dead","timeout":"time",
        "rooms":[{"id":"a","title":"Лес","text":"Тропинка.","rest":true,"exits":["b"]},
                 {"id":"b","title":"Холм","text":"Склон.","exits":["a"]}],
        "items":[{"id":"fur","label":"Мех","text":"Мягкий","price":5},
                 {"id":"herb","label":"Зелье","text":"Лечит","price":4,"count":1,"heal":3},
                 {"id":"coat","label":"Плащ","text":"Крепкий","price":2,"armor":1}],
        "gear":{"scout":{"coat":1}},
        "enemies":[{"id":"wolf","name":"Волк","room":"a","text":"Зверь","dc":2,
                    "attack":3,"speed":2,"style":"brute","hp":12,"gold":3,"xp":3,"loot":{"fur":1}}],
        "endings":[{"id":"dead","title":"Гибель","text":"Путь прерван."},
                   {"id":"time","title":"Закат","text":"Уже поздно."}]
    })
}
fn roll(g: &mut Game, label: &str) {
    select(g, label);
    assert!(g.view.roll.is_some());
    g.advance().unwrap();
}
#[test]
fn initiative_on_first_turn_flee_then_resume_same_wounds_loot_once() {
    let (_root, a) = install(&pack(&forest()));
    let mut outcomes = [false; 2];
    for seed in 0..48 {
        let mut g = a.start(0, seed * 93_107).unwrap();
        select(&mut g, "Волк");
        select(&mut g, "Бросить инициативу");
        assert_eq!(g.view.turn, 1);
        let first = g.view.roll.as_ref().unwrap();
        outcomes[first.success as usize] = true;
        assert!(!first.text.contains("−0"));
        let mut g = a.resume().unwrap();
        g.advance().unwrap();
        assert_eq!(
            g.view.mud.as_ref().unwrap().battle.as_ref().unwrap().round,
            1
        );
        if !outcomes.contains(&false) {
            break;
        }
    }
    assert_eq!(outcomes, [true; 2]);
    let mut g = a.resume().unwrap();
    assert!(g.mud_menu(Menu::Map).is_err());
    g.mud_menu(Menu::Bag).unwrap();
    select(&mut g, "Плащ");
    disabled(&mut g, "Снять");
    g.mud_menu(Menu::Room).unwrap();
    let before = g.view.hp;
    roll(&mut g, "Удар из тени");
    assert_eq!(g.view.hp, before);
    disabled(&mut g, "Удар из тени");
    let battle = g.view.mud.as_ref().unwrap().battle.clone();
    roll(&mut g, "Отступить");
    let mut g = a.resume().unwrap();
    assert!(g.view.mud.as_ref().unwrap().battle.is_none());
    select(&mut g, "Волк");
    select(&mut g, "Продолжить бой");
    assert_eq!(g.view.hp, before);
    assert!(g.view.roll.is_none());
    assert_eq!(g.view.mud.as_ref().unwrap().battle, battle);
    disabled(&mut g, "Удар из тени");
    roll(&mut g, "Тяжёлый удар");
    roll(&mut g, "Быстрый удар");
    let g = a.resume().unwrap();
    assert_eq!((g.view.gold, g.view.level, g.view.points), (6, 2, 1));
    assert!(g.view.items.contains(&("Мех".into(), 1)));
    assert!(g.view.mud.as_ref().unwrap().nearby.is_empty());
    assert!(!g.view.choices.iter().any(|c| c.label == "Волк"));
}

#[test]
fn repeated_failure_costs_but_never_farms_rewards() {
    let mut w = forest();
    w["rooms"][0]["actions"] = json!([{
        "id":"lock","label":"Вскрыть замок","skill":2,"dc":18,
        "cost":{"gold":1},"success":{"text":"Открыто"},
        "failure":{"text":"Заклинило","xp":2,"rep":2,"gain":{"fur":1},"threat":-1}
    }]);
    w["events"] = json!([{"at":2,"text":"Луна взошла"}]);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 0).unwrap();
    assert_eq!(g.view.choices[0].chance, Some(0));
    roll(&mut g, "Вскрыть замок");
    let mut g = a.resume().unwrap();
    select(&mut g, "Вскрыть замок");
    assert!(
        g.view
            .roll
            .as_ref()
            .unwrap()
            .text
            .contains("Новости в дневнике")
    );
    assert!(
        g.view
            .mud
            .as_ref()
            .unwrap()
            .log
            .iter()
            .any(|s| s == "Луна взошла")
    );
    g.advance().unwrap();
    roll(&mut g, "Вскрыть замок");
    disabled(&mut g, "Вскрыть замок");
    assert_eq!(g.view.mud.as_ref().unwrap().reputation, 2);
    assert_eq!(g.view.mud.as_ref().unwrap().threat, 3);
    assert_eq!((g.view.xp, g.view.level, g.view.gold), (2, 1, 0));
    assert!(g.view.items.contains(&("Мех".into(), 1)));
}

#[test]
fn patrol_interrupts_long_wait_and_medicine_costs_one_enemy_response() {
    let mut w = forest();
    w["enemies"][0]["route"] = json!(["b", "a"]);
    w["enemies"][0]["period"] = json!(1);
    w["enemies"][0]["aggressive"] = json!(true);
    w["npcs"] =
        json!([{"id":"merchant","name":"Купец","text":"Здравствуй","route":["a","b"],"period":1}]);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 1).unwrap();
    assert_eq!(g.view.mud.as_ref().unwrap().nearby, ["Купец"]);
    roll(&mut g, "Ждать до сумерек");
    assert_eq!(g.view.turn, 1);
    let mud = g.view.mud.as_ref().unwrap();
    assert_eq!(mud.nearby, ["Волк"]);
    assert!(mud.log.iter().any(|s| s.contains("Купец уходит")));
    for _ in 0..3 {
        if g.view.hp < g.view.max_hp {
            break;
        }
        roll(&mut g, "Быстрый удар");
    }
    let battle = g.view.mud.as_ref().unwrap().battle.clone().unwrap();
    let expected = (g.view.hp + 3).min(g.view.max_hp) - battle.damage.saturating_sub(1);
    let turn = g.view.turn;
    g.mud_menu(Menu::Bag).unwrap();
    select(&mut g, "Зелье");
    select(&mut g, "Использовать");
    let g = a.resume().unwrap();
    let mud = g.view.mud.as_ref().unwrap();
    assert_eq!(mud.battle.as_ref().unwrap().round, battle.round + 1);
    assert_eq!((g.view.hp, g.view.turn), (expected, turn + 1));
    assert!(!g.view.items.iter().any(|(name, _)| name == "Зелье"));
}

#[test]
fn timeout_interrupts_wait_and_fatal_counter_is_saved() {
    let mut w = forest();
    w["limit"] = json!(5);
    w["enemies"][0]["attack"] = json!(15);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 1).unwrap();
    select(&mut g, "Ждать до сумерек");
    assert_eq!(g.status(), Status::Finished(5));
    assert_eq!(a.resume().unwrap().scene_id(), "time");
    let mut g = a.start(0, 1).unwrap();
    select(&mut g, "Волк");
    roll(&mut g, "Бросить инициативу");
    while !g.view.ending {
        roll(&mut g, "Быстрый удар");
    }
    let g = a.resume().unwrap();
    assert_eq!(g.scene_id(), "dead");
    assert_eq!(g.view.hp, 0);
    assert!(g.view.mud.as_ref().unwrap().battle.is_none());
}

#[test]
fn invalid_references_crc_and_replacing_module_never_overwrite_a_campaign() {
    let w = forest();
    let mut malformed = w.clone();
    malformed["rooms"][0]["exits"] = json!(["missing"]);
    let (_root, a) = install(&pack(&malformed));
    assert!(a.start(0, 5).is_err());
    let mut bad = pack(&w);
    *bad.last_mut().unwrap() ^= 1;
    let (_root, a) = install(&bad);
    assert!(a.start(0, 5).is_err());
    let raw = pack(&w);
    let (root, a) = install(&raw);
    let mut g = a.start(0, 5).unwrap();
    let path = root.path().join("games/world.fquest");
    let mut other = w.clone();
    other["limit"] = json!(71);
    fs::write(&path, pack(&other)).unwrap();
    assert!(g.mud_menu(Menu::Travel).is_ok());
    assert!(g.choose(0).is_err());
    assert_eq!(g.view.turn, 0);
    assert_eq!(scan(root.path()).unwrap()[0].status, Status::Fresh);
    fs::write(&path, raw).unwrap();
    g.choose(0).unwrap();
    assert_eq!(a.resume().unwrap().scene_id(), "b");
    let slots = fs::read_dir(root.path().join(".saves")).unwrap();
    for slot in slots {
        let path = slot.unwrap().path();
        if path.to_string_lossy().ends_with("0.sav") {
            fs::write(path, b"FQS1").unwrap();
        }
    }
    assert_eq!(a.resume().unwrap().scene_id(), "a");
}

#[test]
fn threat_ends_last_night_at_the_actual_hour() {
    let (_root, a) = install(WORLD);
    let mut g = a.start(0, 1).unwrap();
    select(&mut g, "Выслушать сотника");
    go(&mut g, "Старая церковь");
    for _ in 0..4 {
        select(&mut g, "Ждать до сумерек");
        select(&mut g, "Ждать до рассвета");
    }
    let g = a.resume().unwrap();
    assert_eq!(g.status(), Status::Finished(93));
    let mud = g.view.mud.as_ref().unwrap();
    assert_eq!((mud.threat, mud.limit, mud.day, mud.hour), (96, 96, 5, 3));
    assert_eq!(mud.message, "Прошло часов: 9");
}

#[test]
fn simultaneous_death_never_awards_loot() {
    let mut w = forest();
    w["rooms"][0]["actions"] =
        json!([{"id":"cut","label":"Кровь","success":{"text":"Рана","hp":-24}}]);
    w["enemies"][0]["hp"] = json!(2);
    w["enemies"][0]["attack"] = json!(7);
    let (_root, a) = install(&pack(&w));
    for seed in 0..24 {
        let mut g = a.start(0, seed * 123_113).unwrap();
        select(&mut g, "Кровь");
        select(&mut g, "Волк");
        roll(&mut g, "Бросить инициативу");
        let Some(b) = &g.view.mud.as_ref().unwrap().battle else {
            continue;
        };
        if b.damage < 6 {
            continue;
        }
        select(&mut g, "Защита и контрудар");
        let g = a.resume().unwrap();
        assert_eq!(g.scene_id(), "dead");
        assert_eq!((g.view.gold, g.view.level, g.view.hp), (3, 1, 0));
        assert!(!g.view.items.iter().any(|(name, _)| name == "Мех"));
        let msg = &g.view.mud.as_ref().unwrap().message;
        assert!(msg.contains("броня") && msg.contains("Ответный удар"));
        assert!(!msg.contains("Победа"));
        return;
    }
    panic!("No opening for the counterattack");
}

#[test]
fn messages_account_for_armor_and_rest() {
    let mut w = forest();
    w["items"][2]["armor"] = json!(9);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 0).unwrap();
    select(&mut g, "Волк");
    roll(&mut g, "Бросить инициативу");
    let mut rest = false;
    let mut armor = false;
    for _ in 0..3 {
        select(&mut g, "Защита и контрудар");
        let msg = &g.view.mud.as_ref().unwrap().message;
        assert!(!msg.contains("−0"));
        rest |= msg.contains("переводит дух");
        armor |= msg.contains("броня");
    }
    assert!(rest && armor);
    assert_eq!(g.view.hp, g.view.max_hp);
}

#[test]
fn world_record_limit_is_checked_before_decoding() {
    let mut w = forest();
    w["rooms"][0]["text"] = json!("x".repeat(96 * 1024));
    let (_root, a) = install(&pack(&w));
    let error = a.start(0, 1).unwrap_err().to_string();
    assert!(error.contains("повреждена запись"), "{error}");
}

#[test]
fn menus_never_touch_sd_and_do_not_consume_randomness() {
    let (root, a) = install(&pack(&forest()));
    let mut g = a.start(0, 777).unwrap();
    let path = root.path().join("games/world.fquest");
    let saves = root.path().join(".saves");
    fs::rename(&path, root.path().join("hidden")).unwrap();
    fs::rename(&saves, root.path().join("backup")).unwrap();
    g.mud_menu(Menu::Map).unwrap();
    g.mud_menu(Menu::Bag).unwrap();
    select(&mut g, "Плащ");
    g.mud_menu(Menu::Journal).unwrap();
    g.mud_menu(Menu::Room).unwrap();
    select(&mut g, "Волк");
    assert!(g.choose(0).is_err());
    assert_eq!(g.view.turn, 0);
    assert!(g.view.roll.is_none());
    assert!(!saves.exists());
    fs::rename(root.path().join("hidden"), &path).unwrap();
    fs::rename(root.path().join("backup"), &saves).unwrap();
    select(&mut g, "Бросить инициативу");
    let mut control = a.start(0, 777).unwrap();
    select(&mut control, "Волк");
    select(&mut control, "Бросить инициативу");
    assert_eq!(g.view.roll, control.view.roll);
    assert_eq!(g.view.mud, control.view.mud);
    assert!(g.advance().is_err()); // another game replaced the slot
}

#[test]
fn prices_follow_reputation_and_threat_without_profitable_round_trips() {
    let mut w = forest();
    w["limit"] = json!(12);
    w["rooms"][0]["actions"] = json!([{"id":"help","label":"Помочь",
        "success":{"text":"Все довольны","rep":2,"gain":{"gold":10}}}]);
    w["npcs"] = json!([{"id":"trader","name":"Торговка","text":"Здравствуй",
        "route":["a"],"stock":{"fur":1}}]);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 1).unwrap();
    select(&mut g, "Торговать");
    disabled(&mut g, "Мех");
    assert!(g.mud_back().unwrap());
    select(&mut g, "Помочь");
    select(&mut g, "Торговать");
    select(&mut g, "Мех");
    assert_eq!(g.view.gold, 9); // normal 5 less reputation discount 1
    disabled(&mut g, "Мех");
    select(&mut g, "Продать");
    select(&mut g, "Мех");
    assert_eq!(g.view.gold, 11); // half the regular price
    assert!(g.mud_back().unwrap());
    for _ in 0..6 {
        select(&mut g, "Ждать час");
    }
    assert_eq!(g.view.mud.as_ref().unwrap().threat, 9);
    select(&mut g, "Торговать");
    select(&mut g, "Мех");
    assert_eq!(g.view.gold, 6); // late game surcharge offsets reputation
}

#[test]
fn journal_contacts_follow_the_clock_and_hide_unknown_stops() {
    let mut w = forest();
    w["npcs"] = json!([
        {"id":"friend","name":"Лесник","text":"Добрый день","route":["a","a","b","a"],"period":6,
         "actions":[{"id":"meet","label":"Познакомиться","success":{"text":"Я Егор."}}]},
        {"id":"stranger","name":"Путник","text":"Прохожий.","route":["a"]}
    ]);
    w["rooms"][1]["rest"] = json!(true);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 777).unwrap();
    g.mud_menu(Menu::Journal).unwrap();
    assert!(!g.view.choices.iter().any(|c| c.label == "Знакомые"));
    g.mud_menu(Menu::Room).unwrap();
    select(&mut g, "Лесник");
    select(&mut g, "Познакомиться");
    let mut g = a.resume().unwrap();
    g.mud_menu(Menu::Journal).unwrap();
    select(&mut g, "Знакомые");
    assert_eq!(g.view.choices.len(), 1);
    select(&mut g, "Лесник");
    assert!(g.view.text.contains("18:00 · Неизведанное место"));
    assert!(g.view.text.contains("Завтра 00:00 · Лес"));
    assert!(!g.view.text.contains("Холм"));
    select(&mut g, "Назад");
    assert_eq!(g.view.title, "Знакомые");
    assert!(g.mud_back().unwrap());
    assert_eq!(g.view.title, "Дневник");
    assert_eq!(g.view.turn, 1);
    go(&mut g, "Холм");
    select(&mut g, "Ждать до сумерек");
    assert!(
        g.view
            .mud
            .as_ref()
            .unwrap()
            .nearby
            .iter()
            .any(|n| n == "Лесник")
    );
    go(&mut g, "Лес");
    let mut g = a.resume().unwrap();
    g.mud_menu(Menu::Journal).unwrap();
    select(&mut g, "Знакомые");
    assert_eq!(g.view.choices[0].hint, "Холм");
    select(&mut g, "Лесник");
    assert!(g.view.text.contains("Сейчас · Холм"));
    assert!(g.view.text.contains("Пешком 1 ч · Холм"));
    assert_eq!(g.view.turn, 13);
}

#[test]
fn shortest_known_route_walks_no_steps_and_uses_the_live_description() {
    let mut w = forest();
    w["rooms"][0]["actions"] = json!([{"id":"fire","label":"Развести огонь",
        "success":{"text":"Искры","flags":["camp"]}}]);
    w["rooms"][0]["variants"] = json!([
        {"requires":["camp"],"night":true,"text":"В темноте тлеет костёр."},
        {"requires":["camp"],"text":"Дым поднимается над поляной."}
    ]);
    w["rooms"][1]["exits"] = json!(["a", "c"]);
    w["rooms"].as_array_mut().unwrap().extend([
        json!({"id":"c","title":"Луг","text":"Травы.","exits":["d","b"]}),
        json!({"id":"d","title":"Пруд","text":"Вода.","exits":["c","x","b"],"rest":true}),
        json!({"id":"x","title":"Тайник","text":"Открытие.","exits":["a"]}),
    ]);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 0).unwrap();
    assert_eq!(g.view.text, "Тропинка.");
    select(&mut g, "Развести огонь");
    assert_eq!(g.view.text, "Дым поднимается над поляной.");
    for room in ["Холм", "Луг", "Пруд"] {
        go(&mut g, room);
    }
    select(&mut g, "Ждать до сумерек");
    let mut g = a.resume().unwrap();
    g.mud_menu(Menu::Map).unwrap();
    select(&mut g, "Лес");
    assert_eq!(
        g.view.text,
        "Пешком 2 ч · Холм → Лес.\nВ темноте тлеет костёр."
    );
    assert!(g.view.choices.iter().all(|c| !c.timed));
    g.mud_back().unwrap();
    assert_eq!(g.view.mud.as_ref().unwrap().menu, Menu::Map);
    assert_eq!((g.view.turn, g.scene_id()), (12, "d"));
    go(&mut g, "Холм");
    go(&mut g, "Лес");
    assert_eq!(g.view.text, "В темноте тлеет костёр.");
    select(&mut g, "Ждать до рассвета");
    assert_eq!(g.view.text, "Дым поднимается над поляной.");

    // Directed, disconnected exit graph. The only return passes through
    // somewhere unexplored. Don't reveal that name or invent a road.
    w["rooms"][3]["exits"] = json!(["x"]);
    let (_root, a) = install(&pack(&w));
    let mut g = a.start(0, 0).unwrap();
    for room in ["Холм", "Луг", "Пруд"] {
        go(&mut g, room);
    }
    g.mud_menu(Menu::Map).unwrap();
    select(&mut g, "Лес");
    assert!(g.view.text.contains("нет открытого пути"));
    assert!(!g.view.text.contains("Тайник"));
}

#[test]
fn invalid_variants_cannot_be_played() {
    for variant in [
        json!({"requires":["missing"],"text":"Описание."}),
        json!({"night":"нет","text":"Описание."}),
        json!({"text":"я".repeat(151)}),
    ] {
        let mut w = forest();
        w["rooms"][0]["variants"] = json!([variant]);
        let (_root, a) = install(&pack(&w));
        assert!(a.start(0, 1).is_err());
    }
}

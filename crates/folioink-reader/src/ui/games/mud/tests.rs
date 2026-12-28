use super::*;
use crate::ui::tests::reader;
use std::fs;

fn fixture() -> (tempfile::TempDir, Reader, ReaderUi) {
    seeded(
        include_bytes!("../../../../../folioink-rpg/tests/fixtures/Вий — Три ночи.fquest"),
        1,
        42,
    )
}

const BLACK_BOOK: &[u8] =
    include_bytes!("../../../../../folioink-rpg/tests/fixtures/Вий — Чёрная книга.fquest");

fn seeded(bytes: &[u8], role: usize, seed: u32) -> (tempfile::TempDir, Reader, ReaderUi) {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("games");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("world.fquest"), bytes).unwrap();
    let a = folioink_rpg::scan(root.path()).unwrap().pop().unwrap();
    a.start(role, seed).unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.configure_games(root.path().into());
    ui.set_language(Language::Russian);
    for label in ["Игры", "Вий", "Продолжить"] {
        ui.choose(&mut r, label).unwrap();
    }
    (root, r, ui)
}

#[test]
fn tapping_the_objective_and_reviewing_notes_party_and_skills_cost_no_time() {
    let (_card, mut r, mut ui) = seeded(BLACK_BOOK, 0, 1);
    choose(&mut ui, &mut r, "Выслушать");
    frame(&mut ui, &mut r);
    let article = page(&ui).article(&Layout::new(&r, ui.language)).join(" ");
    assert!(article.contains("Подозрение") && article.contains("9/9"));
    assert!(article.contains("Он считает не деньги, а тебя и двух конвойных."));
    let Area(x, y, w, h) = page(&ui)
        .buttons(&Layout::new(&r, ui.language))
        .iter()
        .find_map(|b| b.landmark)
        .unwrap();
    ui.tap(&mut r, (x + w / 2) as u32, (y + h / 2) as u32)
        .unwrap();
    assert_eq!(page(&ui).world.menu, MudMenu::Journal);
    for label in ["Записная книжка", "Слухи и мысли"] {
        choose(&mut ui, &mut r, label);
        frame(&mut ui, &mut r);
    }
    assert_eq!(page(&ui).view.turn, 1);
    for label in ["Карта", "Старая церковь", "Позвать Назарку"] {
        choose(&mut ui, &mut r, label);
    }
    let turn = page(&ui).view.turn;
    assert!(page(&ui).world.voice.is_none());
    for label in ["Герой", "Отряд и навыки", "Освоить навык"] {
        choose(&mut ui, &mut r, label);
        frame(&mut ui, &mut r);
        assert_eq!(page(&ui).view.turn, turn);
    }
    assert_eq!(page(&ui).page, 0);
    assert!(page(&ui).pages() > 1);
}

#[test]
fn a_party_can_inspect_two_opponents_and_switch_target_before_spending_a_turn() {
    let (_card, mut r, mut ui) = seeded(BLACK_BOOK, 1, 2);
    for label in ["Выслушать", "Нанять", "Карта", "Конюшня", "Карта", "Камыши"]
    {
        choose(&mut ui, &mut r, label);
    }
    assert!(page(&ui).view.roll.is_some());
    let turn = page(&ui).view.turn;
    for label in ["Продолжить", "Выбрать цель", "Болотница", "Тактика"]
    {
        choose(&mut ui, &mut r, label);
        frame(&mut ui, &mut r);
        assert_eq!(page(&ui).world.tactics.as_ref().unwrap().opponents, 2);
        assert_eq!(page(&ui).view.turn, turn);
    }
    choose(&mut ui, &mut r, "Тяжёлый удар");
    assert!(page(&ui).view.roll.is_some());
    choose(&mut ui, &mut r, "Продолжить");
    assert_eq!(page(&ui).view.turn, turn + 1);
    assert_eq!(page(&ui).world.tactics.as_ref().unwrap().opponents, 1);
    assert!(!page(&ui).world.message.contains("−0"));
    frame(&mut ui, &mut r);
}

fn page(ui: &ReaderUi) -> Page<'_> {
    ui.games.as_ref().unwrap().world_page().unwrap()
}

fn choose(ui: &mut ReaderUi, r: &mut Reader, label: &str) {
    for _ in 0..page(ui).pages() {
        if ui.choose(r, label).is_ok() {
            return;
        }
        ui.choose(r, "Дальше").unwrap();
    }
    panic!("No command {label}");
}

fn frame(ui: &mut ReaderUi, r: &mut Reader) {
    for (w, h) in [(760, 480), (800, 480), (480, 760), (480, 800)] {
        r.state.layout.width = w;
        r.state.layout.height = h;
        let buttons = page(ui).buttons(&Layout::new(r, ui.language));
        assert!(ui.selected < buttons.len());
        for (i, b) in buttons.iter().enumerate() {
            let Area(x, y, bw, bh) = b.area;
            assert!(x + bw <= w as usize && y >= HEAD && y + bh <= h as usize);
            assert!(bh >= 42 && bw >= 64, "small target {}", b.label);
            for other in &buttons[..i] {
                let Area(l, t, ow, oh) = other.area;
                assert!(x + bw <= l || y + bh <= t || l + ow <= x || t + oh <= y);
            }
        }
        let pixels = ui.render(r, 2).unwrap();
        assert_eq!(pixels.len(), (w * h) as usize);
    }
}

#[test]
fn the_room_tabs_actions_and_complete_text_do_not_share_hit_targets() {
    let (_card, mut r, mut ui) = fixture();
    assert_eq!(page(&ui).world.room, "Двор сотника");
    assert!(page(&ui).pages() >= 2);
    frame(&mut ui, &mut r);
    ui.tap(&mut r, 437, 465).unwrap();
    assert_eq!(page(&ui).page, 1);
    frame(&mut ui, &mut r);
    ui.swipe(&mut r, false).unwrap();
    assert_eq!(page(&ui).page, 0);
    ui.tap(&mut r, 155, 200).unwrap();
    assert_eq!(page(&ui).details, Some(0));
    frame(&mut ui, &mut r);
    ui.edge_back(&mut r).unwrap();
    assert!(page(&ui).details.is_none());
    for (x, m) in [
        (144, MudMenu::Map),
        (240, MudMenu::Journal),
        (335, MudMenu::Bag),
        (46, MudMenu::Room),
    ] {
        ui.tap(&mut r, x, 761).unwrap();
        assert_eq!(page(&ui).world.menu, m);
        frame(&mut ui, &mut r);
    }
    ui.tap(&mut r, 431, 761).unwrap();
    assert!(page(&ui).hero);
    ui.back(&mut r).unwrap();
    assert_eq!(page(&ui).view.turn, 0);
    // A physical select spends time exactly once; reading the outcome never does.
    ui.select(&mut r).unwrap();
    assert_eq!(page(&ui).view.turn, 1);
    assert!(page(&ui).world.objective.is_some());
    let message = page(&ui).world.message.clone();
    ui.choose(&mut r, "Подробнее").unwrap();
    let article = page(&ui).article(&Layout::new(&r, ui.language)).join(" ");
    assert!(article.contains(&message));
    ui.swipe(&mut r, true).unwrap();
    assert_eq!(page(&ui).details, Some(1));
    frame(&mut ui, &mut r);
    ui.edge_back(&mut r).unwrap();
    assert_eq!(page(&ui).view.turn, 1);
    ui.tap(&mut r, 442, 33).unwrap();
    assert!(!ui.is_open());
}

#[test]
fn talk_quest_buy_and_equip_spend_turns_only_when_committed() {
    let (_card, mut r, mut ui) = fixture();
    for label in ["Выслушать сотника", "Пан сотник"] {
        choose(&mut ui, &mut r, label);
    }
    assert_eq!(page(&ui).world.menu, MudMenu::Talk);
    assert!(!page(&ui).after_action);
    assert_eq!(page(&ui).view.turn, 1);
    choose(&mut ui, &mut r, "Зачем она");
    assert!(page(&ui).after_action);
    frame(&mut ui, &mut r);
    ui.edge_back(&mut r).unwrap();
    assert_eq!(page(&ui).world.menu, MudMenu::Room);
    for label in [
        "Журнал",
        "Первая ночь",
        "Карта",
        "Торговые ряды",
        "Торговать",
    ] {
        choose(&mut ui, &mut r, label);
    }
    assert_eq!(page(&ui).view.turn, 3);
    let coins = page(&ui).view.gold;
    choose(&mut ui, &mut r, "Свеча");
    assert_eq!(page(&ui).view.turn, 4);
    assert!(page(&ui).view.gold < coins);
    assert!(page(&ui).world.message.contains("Свеча"));
    assert!(page(&ui).after_action);
    frame(&mut ui, &mut r);
    for label in ["Сумка", "Сабля", "Снять"] {
        choose(&mut ui, &mut r, label);
    }
    assert_eq!(page(&ui).view.turn, 5);
    assert!(page(&ui).world.weapon.is_none());
    assert!(page(&ui).after_action);
    choose(&mut ui, &mut r, "Сабля");
    choose(&mut ui, &mut r, "Надеть");
    assert_eq!(page(&ui).world.weapon.as_deref(), Some("Сабля"));
    assert_eq!(page(&ui).view.turn, 6);
}

#[test]
fn initiative_and_enemy_intent_survive_reader_restart() {
    let (_card, mut r, mut ui) = fixture();
    for label in ["Карта", "Сливовый сад", "Чёрный пёс", "Бросить инициативу"]
    {
        choose(&mut ui, &mut r, label);
    }
    let roll = page(&ui).view.roll.clone().unwrap();
    let turn = page(&ui).view.turn;
    frame(&mut ui, &mut r);
    ui.home(&mut r).unwrap();
    for label in ["Игры", "Вий", "Продолжить"] {
        ui.choose(&mut r, label).unwrap();
    }
    assert_eq!(page(&ui).view.roll.as_ref(), Some(&roll));
    ui.select(&mut r).unwrap();
    let enemy = page(&ui).world.battle.as_ref().unwrap().clone();
    assert!(!enemy.intent.is_empty());
    frame(&mut ui, &mut r);
    assert!(ui.choose(&mut r, "Карта").is_err());
    ui.choose(&mut r, "Сумка").unwrap();
    ui.back(&mut r).unwrap();
    assert_eq!(page(&ui).world.menu, MudMenu::Battle);
    ui.swipe(&mut r, true).unwrap();
    assert!(
        ui.game_menu(&r)
            .iter()
            .any(|(label, _)| label == "Отступить")
    );
    ui.swipe(&mut r, false).unwrap();
    assert_eq!(page(&ui).view.turn, turn);
    ui.choose(&mut r, "Защита").unwrap();
    assert_eq!(page(&ui).view.turn, turn + 1);
    assert_eq!(
        page(&ui).world.battle.as_ref().unwrap().round,
        enemy.round + 1
    );
    frame(&mut ui, &mut r);
}

#[test]
fn map_markers_labels_and_locked_or_off_page_routes_are_consistent() {
    let (_card, mut r, mut ui) = fixture();
    // The label itself and the little marker both count as a hit.
    ui.choose(&mut r, "Карта").unwrap();
    ui.tap(&mut r, 338, 170).unwrap(); // market
    assert_eq!(page(&ui).world.room, "Торговые ряды");
    ui.choose(&mut r, "Карта").unwrap();
    ui.tap(&mut r, 131, 196).unwrap(); // return to yard
    assert_eq!(page(&ui).world.room, "Двор сотника");
    ui.choose(&mut r, "Карта").unwrap();
    ui.tap(&mut r, 350, 349).unwrap(); // orchard
    assert_eq!(page(&ui).world.room, "Сливовый сад");
    ui.choose(&mut r, "Карта").unwrap();
    assert_eq!(page(&ui).pages(), 2);
    assert_eq!(ui.tap(&mut r, 345, 172).unwrap(), Effect::Unchanged); // locked bedroom
    assert_eq!(ui.tap(&mut r, 349, 197).unwrap(), Effect::Unchanged);
    frame(&mut ui, &mut r);
    ui.swipe(&mut r, true).unwrap();
    assert_eq!(page(&ui).page, 1);
    assert!(
        page(&ui)
            .buttons(&Layout::new(&r, ui.language))
            .iter()
            .all(|b| b.landmark.is_none())
    );
    frame(&mut ui, &mut r);
    ui.swipe(&mut r, false).unwrap();
    assert_eq!(page(&ui).view.turn, 3);
    r.state.layout.width = 800;
    r.state.layout.height = 480;
    assert_eq!(ui.tap(&mut r, 291, 182).unwrap(), Effect::Unchanged);
    ui.tap(&mut r, 109, 182).unwrap();
    assert_eq!(page(&ui).world.room, "Двор сотника");
    assert_eq!(page(&ui).view.turn, 4);
}

#[test]
fn three_nights_spend_a_skill_point_resume_final_and_confirm_replacement() {
    let (card, mut r, mut ui) = fixture();
    // Replace the test save and play a complete campaign from the shelf.
    ui.home(&mut r).unwrap();
    for label in ["Игры", "Вий", "Новая партия", "Бурсак", "Начать заново"]
    {
        ui.choose(&mut r, label).unwrap();
    }
    for label in ["Выслушать сотника", "Карта", "Старая церковь"]
    {
        choose(&mut ui, &mut r, label);
    }
    assert_eq!(ui.tap(&mut r, 150, 512).unwrap(), Effect::Unchanged);
    assert_eq!(page(&ui).view.turn, 2);
    for label in [
        "Ждать до сумерек",
        "Обвести гроб мелом",
        "Ждать до рассвета",
        "Ждать до сумерек",
        "Подставить плечо",
        "Герой",
    ] {
        choose(&mut ui, &mut r, label);
    }
    frame(&mut ui, &mut r);
    assert_eq!((page(&ui).view.level, page(&ui).view.points), (2, 1));
    ui.tap(&mut r, 140, 642).unwrap();
    assert_eq!(page(&ui).view.values[2], 6);
    assert_eq!(page(&ui).view.points, 0);
    assert_eq!(page(&ui).view.turn, 37);
    frame(&mut ui, &mut r);
    for label in [
        "Мир",
        "Ждать до рассвета",
        "Ждать до сумерек",
        "Зажмуриться",
    ] {
        choose(&mut ui, &mut r, label);
    }
    assert!(page(&ui).view.roll.is_some());
    assert!(ui.choose(&mut r, "Новая партия").is_err());
    ui.select(&mut r).unwrap();
    frame(&mut ui, &mut r);
    assert!(page(&ui).view.ending);
    let end = page(&ui).view.title.clone();
    for label in ["Новая партия", "Конокрад", "Отмена"] {
        ui.choose(&mut r, label).unwrap();
    }
    assert_eq!(
        folioink_rpg::scan(card.path()).unwrap()[0].status,
        Status::Finished(61)
    );
    ui.edge_back(&mut r).unwrap();
    ui.choose(&mut r, "Посмотреть финал").unwrap();
    assert_eq!(page(&ui).view.title, end);
    for label in ["Новая партия", "Конокрад", "Начать заново"] {
        ui.choose(&mut r, label).unwrap();
    }
    assert_eq!(page(&ui).view.turn, 0);
    assert_eq!(page(&ui).view.role.label, "Конокрад");
    assert_eq!(
        folioink_rpg::scan(card.path()).unwrap()[0].status,
        Status::Playing(0)
    );
}

#[test]
fn friends_and_inspecting_a_far_room_never_move_the_clock() {
    let (_card, mut r, mut ui) = fixture();
    for label in [
        "Выслушать сотника",
        "Пан сотник",
        "Зачем она",
        "Карта",
        "Торговые ряды",
        "Торговать",
        "Свеча",
        "Карта",
        "Двор сотника",
        "Карта",
        "Сливовый сад",
        "Карта",
        "Торговые ряды",
    ] {
        choose(&mut ui, &mut r, label);
    }
    assert_eq!(page(&ui).world.room, "Сливовый сад");
    assert_eq!(page(&ui).view.turn, 6);
    assert!(page(&ui).view.text.contains("Двор сотника"));
    frame(&mut ui, &mut r);
    for label in ["Журнал", "Знакомые", "Пан сотник"] {
        choose(&mut ui, &mut r, label);
    }
    assert_eq!(page(&ui).world.menu, MudMenu::Journal);
    assert!(page(&ui).world.detail);
    frame(&mut ui, &mut r);
    ui.edge_back(&mut r).unwrap();
    choose(&mut ui, &mut r, "Одарка");
    assert!(page(&ui).view.text.contains("Торговые ряды"));
    ui.edge_back(&mut r).unwrap();
    ui.edge_back(&mut r).unwrap();
    ui.edge_back(&mut r).unwrap();
    assert_eq!(page(&ui).world.menu, MudMenu::Room);
    assert_eq!(page(&ui).world.room, "Сливовый сад");
    assert_eq!(page(&ui).view.turn, 6);
}

#[test]
fn game_language_follows_device_or_persists_for_one_module_without_restarting() {
    let (card, mut r, mut ui) = seeded(BLACK_BOOK, 0, 1);
    choose(&mut ui, &mut r, "Выслушать");
    let before = page(&ui).world.clone();
    for name in ["Герой", "Язык игры", "English", "Return"] {
        ui.choose(&mut r, name).unwrap();
        for (w, h) in [(800, 480), (480, 800)] {
            r.state.layout.width = w;
            r.state.layout.height = h;
            ui.render(&mut r, 2).unwrap();
        }
    }
    assert_eq!(ui.language, Language::Russian);
    assert_eq!(page(&ui).world.objective.as_deref(), Some("Graveyard"));
    assert_eq!(page(&ui).view.turn, 1);
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.configure_games(card.path().into());
    for name in ["Игры", "Viy", "Language", "Как на устройстве", "Продолжить"]
    {
        ui.choose(&mut r, name).unwrap();
    }
    assert_eq!(page(&ui).world, &before);
    ui.home(&mut r).unwrap();
    ui.set_language(Language::English);
    for name in ["Games", "Viy", "Continue"] {
        ui.choose(&mut r, name).unwrap();
    }
    assert_eq!(page(&ui).world.objective.as_deref(), Some("Graveyard"));
    assert_eq!(page(&ui).view.turn, 1);
}

#[test]
fn kazakh_game_language_can_override_russian_controls_and_return_to_device() {
    let (card, mut r, mut ui) = seeded(BLACK_BOOK, 0, 1);
    for name in ["Герой", "Язык игры", "Қазақша", "Оралу"] {
        ui.choose(&mut r, name).unwrap();
        ui.render(&mut r, 2).unwrap();
    }
    assert_eq!(ui.language, Language::Russian);
    assert_eq!(page(&ui).world.room, "Жүзбасының ауласы");
    assert_eq!(page(&ui).view.turn, 0);
    assert_eq!(
        folioink_rpg::scan(card.path()).unwrap()[0].preferred_language(),
        Some("kk")
    );
    for name in ["Кейіпкер", "Ойын тілі", "Как на устройстве", "Вернуться"]
    {
        ui.choose(&mut r, name).unwrap();
    }
    assert_eq!(page(&ui).world.room, "Двор сотника");
    assert_eq!(page(&ui).view.turn, 0);
}

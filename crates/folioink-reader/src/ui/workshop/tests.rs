use super::*;
use crate::ui::tests::reader;
fn setup(ru: bool, with_viy: bool) -> (tempfile::TempDir, Reader, ReaderUi) {
    let card = tempfile::tempdir().unwrap();
    let mut ui = ReaderUi::default();
    let mut r = reader();
    if with_viy {
        let folder = card.path().join("games");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(
            folder.join("story.fquest"),
            include_bytes!("../../../../folioink-rpg/tests/fixtures/Вий — Чёрная книга.fquest"),
        )
        .unwrap();
    }
    ui.configure_games(card.path().to_owned());
    ui.set_language(if ru {
        Language::Russian
    } else {
        Language::English
    });
    ui.choose(&mut r, if ru { "Игры" } else { "Games" })
        .unwrap();
    (card, r, ui)
}

fn frame(ui: &ReaderUi, r: &mut Reader) {
    for (w, h) in [(760, 480), (800, 480), (480, 760), (480, 800)] {
        r.state.layout.width = w;
        r.state.layout.height = h;
        let pixels = ui.render(r, 2).unwrap();
        assert_eq!(pixels.len(), (w * h) as usize);
    }
}
fn replace(ui: &mut ReaderUi, r: &mut Reader, name: &str) {
    assert!(ui.is_editing());
    ui.key_action(keyboard::Action::Clear);
    for c in name.chars() {
        ui.type_char(c);
    }
    ui.submit_edit(r);
    assert!(!ui.is_editing());
}

#[test]
fn create_by_touch_preview_and_return_to_editing_then_publish() {
    let (card, mut r, mut ui) = setup(false, false);
    ui.tap(&mut r, 350, 760).unwrap();
    assert!(ui.panel == Some(Panel::Workshop));
    ui.tap(&mut r, 290, 145).unwrap();
    frame(&ui, &mut r);
    for name in ["Campaign", "Title", "Original"] {
        ui.choose(&mut r, name).unwrap();
    }
    frame(&ui, &mut r);
    replace(&mut ui, &mut r, "Far shore");
    ui.back(&mut r).unwrap();
    ui.back(&mut r).unwrap();
    ui.tap(&mut r, 60, 761).unwrap();
    assert!(ui.workshop.as_ref().unwrap().notice.contains("Verified"));
    ui.tap(&mut r, 240, 761).unwrap();
    ui.choose(&mut r, "Traveller").unwrap();
    assert!(ui.workshop.as_ref().unwrap().trial.is_some());
    ui.back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Workshop));
    assert!(ui.workshop.as_ref().unwrap().trial.is_none());
    assert!(folioink_rpg::scan(card.path()).unwrap().is_empty());
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "Keep editing").unwrap();
    ui.tap(&mut r, 405, 749).unwrap();
    assert!(ui.panel == Some(Panel::Games));
    let first = folioink_rpg::scan(card.path()).unwrap().remove(0);
    assert_eq!(first.title, "Far shore");
    assert_eq!(first.status, folioink_rpg::Status::Fresh);
    ui.choose(&mut r, "Far shore").unwrap();
    ui.choose(&mut r, "Traveller").unwrap();
}

#[test]
fn edit_viy_source_and_translation_with_real_keyboard_then_test_language() {
    let (card, mut r, mut ui) = setup(true, true);
    for name in ["Мастерская", "Вий", "Локации", "Двор сотника", "Название"]
    {
        ui.choose(&mut r, name).unwrap();
    }
    frame(&ui, &mut r);
    ui.tap(&mut r, 401, 145).unwrap();
    replace(&mut ui, &mut r, "Дворик");
    frame(&ui, &mut r);
    capture(&ui, &mut r, "review");
    ui.tap(&mut r, 401, 470).unwrap();
    assert_eq!(ui.workshop.as_ref().unwrap().text, "Captain’s Yard");
    replace(&mut ui, &mut r, "Small yard");
    ui.back(&mut r).unwrap();
    let before = ui.selected;
    ui.tap(&mut r, 76, 764).unwrap();
    assert_eq!(ui.selected, before);
    ui.tap(&mut r, 245, 764).unwrap();
    assert!(ui.game_menu(&r).iter().any(|(text, _)| text == "Language"));
    ui.select(&mut r).unwrap();
    frame(&ui, &mut r);
    ui.edge_back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Workshop));
    ui.choose(&mut r, "На полку").unwrap();
    // The renamed source also had a Kazakh translation. The first
    // publication request opens this pending review automatically.
    assert_eq!(
        ui.workshop.as_ref().unwrap().text_language(true),
        Language::Kazakh
    );
    ui.choose(&mut r, "Принять").unwrap();
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "На полку").unwrap();
    assert!(ui.game_menu(&r)[ui.selected].0.ends_with("Копия 1"));
    frame(&ui, &mut r);
    let mut all = folioink_rpg::scan(card.path()).unwrap();
    assert_eq!(all.len(), 2);
    let copy = all.iter_mut().find(|a| a.id.starts_with("draft_")).unwrap();
    copy.set_language("kk").unwrap();
    assert_eq!(
        copy.start(0, 4).unwrap().view.mud.unwrap().room,
        "Жүзбасының ауласы"
    );
    copy.set_language("en").unwrap();
    assert_eq!(
        copy.start(0, 4).unwrap().view.mud.unwrap().room,
        "Small yard"
    );
    assert!(
        !card
            .path()
            .join("games")
            .read_dir()
            .unwrap()
            .any(|e| e.unwrap().path().is_dir())
    );
}

#[test]
fn add_connected_room_actor_and_command_with_ending() {
    let (card, mut r, mut ui) = setup(true, false);
    for name in [
        "Мастерская",
        "Новая кампания",
        "Локации",
        "Берег",
        "Новая локация",
        "Новый житель",
        "Новое действие",
        "Успех",
        "После действия",
        "Дома",
    ] {
        ui.choose(&mut r, name)
            .unwrap_or_else(|e| panic!("{name} {e}"));
        frame(&ui, &mut r);
    }
    ui.home(&mut r).unwrap();
    for name in ["Игры", "Мастерская", "Проверить"] {
        ui.choose(&mut r, name).unwrap();
    }
    assert!(ui.workshop.as_ref().unwrap().notice.contains("Проверено"));
    ui.choose(&mut r, "На полку").unwrap();
    let copy = folioink_rpg::scan(card.path()).unwrap().remove(0);
    let world = &Draft::open(&copy).unwrap().data["world"];
    assert_eq!(world["rooms"][0]["exits"][1], world["rooms"][2]["id"]);
    assert_eq!(world["rooms"][2]["exits"][0], world["rooms"][0]["id"]);
    assert_eq!(
        world["npcs"][0]["actions"][0]["success"]["ending"],
        "crossed"
    );
}

fn capture(ui: &ReaderUi, r: &mut Reader, name: &str) {
    let Some(path) = std::env::var_os("FOLIOINK_WORKSHOP_SHOTS") else {
        return;
    };
    std::fs::create_dir_all(&path).unwrap();
    for (w, h) in [(760, 480), (480, 800)] {
        r.state.layout.width = w;
        r.state.layout.height = h;
        let pixels = ui.render(r, 2).unwrap();
        let file =
            std::fs::File::create(std::path::Path::new(&path).join(format!("{name}-{w}.png")))
                .unwrap();
        let mut png = png::Encoder::new(file, w, h);
        png.set_color(png::ColorType::Grayscale);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
    }
}

#[test]
fn translations_guide_review_missing_and_clear() {
    let (_card, mut r, mut ui) = setup(true, true);
    for name in ["Мастерская", "Вий"] {
        ui.choose(&mut r, name).unwrap();
    }
    capture(&ui, &mut r, "campaign");
    assert!(
        ui.workshop
            .as_ref()
            .unwrap()
            .progress(Language::Russian)
            .contains("863/863"),
        "{}",
        ui.workshop.as_ref().unwrap().progress(Language::Russian)
    );
    ui.choose(&mut r, "Переводы").unwrap();
    capture(&ui, &mut r, "pair");
    ui.choose(&mut r, "Оригинал").unwrap();
    replace(&mut ui, &mut r, "Панночка");
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "На полку").unwrap();
    assert!(ui.workshop.as_ref().unwrap().notice.contains("публикацией"));
    capture(&ui, &mut r, "publish-block");
    ui.choose(&mut r, "Принять").unwrap();
    assert!(
        ui.workshop
            .as_ref()
            .unwrap()
            .progress(Language::Russian)
            .contains("863/863")
    );
    ui.choose(&mut r, "Перевод").unwrap();
    replace(&mut ui, &mut r, "");
    assert!(
        ui.workshop
            .as_ref()
            .unwrap()
            .progress(Language::Russian)
            .contains("862/863")
    );
    capture(&ui, &mut r, "missing");
    ui.choose(&mut r, "Следующая").unwrap();
    ui.choose(&mut r, "Пропуски").unwrap();
    assert_eq!(
        ui.workshop.as_ref().unwrap().rows(Language::Russian, false)[0].hint,
        "Панночка"
    );
    ui.choose(&mut r, "Перевод").unwrap();
    replace(&mut ui, &mut r, "The young lady");
    ui.choose(&mut r, "Готово").unwrap();
    ui.choose(&mut r, "Локации").unwrap();
    ui.choose(&mut r, "Captain").unwrap();
    capture(&ui, &mut r, "room");
    ui.choose(&mut r, "Текст").unwrap();
    frame(&ui, &mut r);
    capture(&ui, &mut r, "text");
    ui.choose(&mut r, "Перевод").unwrap();
    frame(&ui, &mut r);
    capture(&ui, &mut r, "keyboard");
    replace(&mut ui, &mut r, &"Wide ".repeat(100));
    frame(&ui, &mut r);
    capture(&ui, &mut r, "long");
    ui.tap(&mut r, 420, 684).unwrap();
    assert!(matches!(&ui.workshop.as_ref().unwrap().page,Page::Pair(p) if p.scroll==[0,1]));
}

#[test]
fn browser_launch_is_device_only() {
    let (card, mut r, mut ui) = setup(false, false);
    ui.choose(&mut r, "Workshop").unwrap();
    assert!(
        !ui.workshop_menu()
            .iter()
            .any(|(name, _)| name == "In a browser")
    );
    ui.set_device_available(true);
    capture(&ui, &mut r, "browser");
    ui.choose(&mut r, "In a browser").unwrap();
    assert_eq!(
        ui.take_device_event(),
        Some(crate::ui::DeviceEvent::Workshop)
    );
    ui.set_device_view("Workshop", Vec::new()).unwrap();
    Draft::new(false)
        .stage(card.path())
        .unwrap()
        .publish()
        .unwrap();
    ui.set_device_view("Connected", Vec::new()).unwrap();
    ui.close_device();
    assert!(ui.panel == Some(Panel::Workshop));
    assert_eq!(ui.selected, 1);
    ui.choose(&mut r, "Night Crossing").unwrap();
    assert!(matches!(ui.workshop.as_ref().unwrap().page, Page::Project));
}

#[test]
fn tap_and_edit_inside_a_shared_translation_keeps_both_sources() {
    let (card, mut r, mut ui) = setup(false, false);
    ui.choose(&mut r, "Workshop").unwrap();
    let mut draft = Draft::new(false);
    draft.data["name"] = json!("Riverbank");
    draft.words.insert("Riverbank".into(), "Берег".into());
    ui.workshop
        .as_mut()
        .unwrap()
        .project(draft, Language::English, true);
    for name in ["Locations", "Riverbank", "Title", "Translation"] {
        ui.choose(&mut r, name).unwrap();
    }
    frame(&ui, &mut r);
    ui.tap(&mut r, 26, 224).unwrap();
    assert_eq!(ui.workshop.as_ref().unwrap().caret, 0);
    ui.tap(&mut r, 355, 340).unwrap();
    assert_eq!(ui.workshop.as_ref().unwrap().caret, 2);
    ui.type_char('ё');
    assert_eq!(ui.query(), "Бёерег");
    ui.delete_char();
    ui.delete_char();
    ui.type_char('б');
    ui.submit_edit(&mut r);
    let s = ui.workshop.as_ref().unwrap();
    assert_eq!(s.rows(Language::English, false)[1].hint, "берег");
    assert_eq!(s.draft.as_ref().unwrap().data["name"], "Riverbank");
    ui.choose(&mut r, "Original").unwrap();
    replace(&mut ui, &mut r, "Riverbank 2");
    ui.choose(&mut r, "Translation").unwrap();
    assert_eq!(ui.query(), "берег");
    replace(&mut ui, &mut r, "Другой берег");
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "Publish").unwrap();
    let all = folioink_rpg::scan(card.path()).unwrap();
    let reopened = Draft::open(&all[0]).unwrap();
    assert_eq!(reopened.words["Riverbank"], "берег");
    assert_eq!(reopened.words["Riverbank 2"], "Другой берег");
    assert_eq!(reopened.data["world"]["rooms"][0]["title"], "Riverbank 2");
}

#[test]
fn unusual_paths_empty_optional_text_and_added_locations_refresh_the_catalog() {
    let (_card, mut r, mut ui) = setup(false, false);
    ui.choose(&mut r, "Workshop").unwrap();
    let mut d = Draft::new(false);
    d.data["meta/~/one"] = json!({"title":"A side story","id":"invisible"});
    d.data["world"]["rooms"][0]["text"] = json!("");
    let s = ui.workshop.as_mut().unwrap();
    s.project(d, Language::English, true);
    let path = "/meta~1~0~1one/title";
    assert!(s.open_pair(Some(path.to_owned()), 0).is_some());
    ui.choose(&mut r, "Original").unwrap();
    replace(&mut ui, &mut r, "Another tale");
    ui.back(&mut r).unwrap();
    let s = ui.workshop.as_ref().unwrap();
    assert_eq!(
        s.draft.as_ref().unwrap().data["meta/~/one"]["title"],
        "Another tale"
    );
    for name in ["Locations", "Riverbank", "Text"] {
        ui.choose(&mut r, name).unwrap();
    }
    replace(&mut ui, &mut r, "A long road.");
    ui.choose(&mut r, "Text").unwrap();
    assert_eq!(
        ui.workshop.as_ref().unwrap().rows(Language::English, false)[0].hint,
        "A long road."
    );
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "Add location").unwrap();
    ui.choose(&mut r, "Title").unwrap();
    assert_eq!(
        ui.workshop.as_ref().unwrap().rows(Language::English, false)[0].hint,
        "New place"
    );
}

#[test]
fn identical_titles_and_revisions_use_the_same_copy_numbers_on_both_screens() {
    for ru in [true, false] {
        let (card, mut r, mut ui) = setup(ru, false);
        let t = |a, b| if ru { a } else { b };
        let root = card.path();
        Draft::new(ru).stage(root).unwrap().publish().unwrap();
        let original = folioink_rpg::scan(root).unwrap().remove(0);
        for i in 1..=2 {
            let mut d = Draft::open(&original).unwrap();
            d.data["name"] = json!(format!("Mira {i}"));
            d.stage(root).unwrap().publish().unwrap();
        }
        let games = folioink_rpg::scan(root).unwrap();
        assert!(
            games
                .iter()
                .all(|a| a.title == original.title && a.revision == original.revision)
        );
        ui.open_games();
        let mut shelf: Vec<_> = ui
            .game_menu(&r)
            .into_iter()
            .take(2)
            .map(|(s, _)| s)
            .collect();
        if ru {
            capture(&ui, &mut r, "copies-shelf");
        }
        ui.choose(&mut r, t("Дальше", "Next")).unwrap();
        shelf.push(ui.game_menu(&r)[0].0.clone());
        ui.choose(&mut r, t("Мастерская", "Workshop")).unwrap();
        if ru {
            capture(&ui, &mut r, "copies-workshop");
        }
        let menu: Vec<_> = ui
            .workshop_menu()
            .into_iter()
            .skip(1)
            .map(|(s, _)| s)
            .collect();
        assert_eq!(shelf, menu);
        assert!(menu.contains(&original.title));
        for i in 1..=2 {
            let badge = format!("{} {i}", t("Копия", "Copy"));
            let title = format!("{} · {badge}", original.title);
            assert!(
                ui.workshop
                    .as_ref()
                    .unwrap()
                    .rows(
                        if ru {
                            Language::Russian
                        } else {
                            Language::English
                        },
                        false
                    )
                    .iter()
                    .any(|row| row.label == title && row.hint == badge)
            );
            ui.choose(&mut r, &title).unwrap();
            assert_eq!(
                ui.workshop.as_ref().unwrap().draft.as_ref().unwrap().data["name"],
                format!("Mira {i}")
            );
            ui.back(&mut r).unwrap();
        }
    }
}

#[test]
fn kazakh_workshop_keeps_reviews_separate_after_a_source_edit() {
    let (_card, mut r, mut ui) = setup(true, true);
    ui.home(&mut r).unwrap();
    ui.set_language(Language::Kazakh);
    for label in ["Ойындар", "Шеберхана", "Вий"] {
        ui.choose(&mut r, label).unwrap();
        frame(&ui, &mut r);
    }
    let studio = ui.workshop.as_mut().unwrap();
    assert_eq!(studio.text_language(false), Language::Russian);
    assert_eq!(studio.text_language(true), Language::Kazakh);
    let path = "/world/rooms/0/title";
    let source = studio
        .draft
        .as_ref()
        .unwrap()
        .data
        .pointer(path)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    let revised = "Перед грозой";
    studio.catalog.revise(
        studio.draft.as_ref().unwrap(),
        path,
        revised,
        Language::Kazakh,
        &mut studio.notice,
    );
    studio.set(path, json!(revised));
    studio.catalog.refresh(studio.draft.as_ref().unwrap());
    let kk = studio.catalog.review[revised].clone();
    assert_eq!(kk, studio.draft.as_ref().unwrap().words[&source]);
    ui.choose(&mut r, "Аударма тілі").unwrap();
    let studio = ui.workshop.as_ref().unwrap();
    assert_eq!(studio.text_language(true), Language::English);
    assert_eq!(
        studio.catalog.review[revised],
        studio.draft.as_ref().unwrap().words[&source]
    );
    assert_ne!(studio.catalog.review[revised], kk);
    ui.choose(&mut r, "Аударма тілі").unwrap();
    assert_eq!(ui.workshop.as_ref().unwrap().catalog.review[revised], kk);
}

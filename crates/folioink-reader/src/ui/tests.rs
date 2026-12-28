use super::*;
use crate::{
    document::Document,
    layout::{Font, Fonts, Hyphenation},
};

pub(super) fn reader() -> Reader {
    reader_with_text("Текст для чтения.")
}

fn reader_with_text(text: &str) -> Reader {
    let font = include_bytes!("../../../../tests/fixtures/DejaVuSerif.ttf");
    Reader::new(
        Document::from_text("Книга", text).unwrap(),
        Fonts::new(Font::from_bytes(font.to_vec()).unwrap()),
        Default::default(),
    )
    .unwrap()
}

#[test]
fn top_right_tap_toggles_the_current_position_and_its_ribbon() {
    let mut r = reader_with_text(&"Текст для чтения. ".repeat(200));
    let mut ui = ReaderUi::default();
    let id = r.document.metadata.id.clone();
    let start = r.position();
    let original = ui.render(&mut r, 4).unwrap();
    let width = r.state.layout.width as usize;
    assert_eq!(ui.tap(&mut r, 416, 63).unwrap(), Effect::Redraw);
    assert!(!ui.is_open() && !ui.is_navigating());
    assert_eq!(r.position(), start);
    let marks = &r.state.books[&id].bookmarks;
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].location, start);
    let marked = ui.render(&mut r, 4).unwrap();
    assert_ne!(marked[width - 12], original[width - 12]);
    assert!(original.iter().zip(&marked).enumerate().all(|(i, (a, b))| {
        a == b || (i / width < 32 && i % width >= width - r.state.layout.margin as usize)
    }));
    r.state.inverted = true;
    let inverted = ui.render(&mut r, 4).unwrap();
    assert_eq!(inverted[width - 12], 255);
    r.state.inverted = false;
    for (x, y) in [(415, 0), (479, 64)] {
        ui.tap(&mut r, x, y).unwrap();
        while ui.is_navigating() {
            ui.poll_navigation(&mut r);
        }
        assert_ne!(r.position(), start);
        assert_eq!(ui.render(&mut r, 4).unwrap()[width - 12], 255);
        r.dispatch(Action::Previous).unwrap();
        assert_eq!(r.position(), start);
        assert!(ui.render(&mut r, 4).unwrap() == marked);
    }
    assert_eq!(ui.tap(&mut r, 479, 0).unwrap(), Effect::Redraw);
    assert!(r.state.books[&id].bookmarks.is_empty());
    assert_eq!(r.position(), start);
    assert!(ui.render(&mut r, 4).unwrap() == original);
}

#[test]
fn top_right_tap_respects_focus_and_menus() {
    let mut r = reader_with_text(&"Текст для чтения. ".repeat(20));
    let mut ui = ReaderUi {
        focus_line: Some(0),
        ..Default::default()
    };
    ui.tap(&mut r, 470, 14).unwrap();
    assert_eq!(ui.focus_line, Some(1));
    ui.edge_back(&mut r).unwrap();
    ui.open_library();
    ui.tap(&mut r, 470, 14).unwrap();
    assert!(r.state.books.values().all(|b| b.bookmarks.is_empty()));
}

#[test]
fn edge_back_restores_the_opened_book_after_focus_history_and_reading_tools() {
    let dir = tempfile::tempdir().unwrap();
    for n in 0..8 {
        std::fs::write(
            dir.path().join(format!("Book {n}.txt")),
            format!("Book {n}. ").repeat(800),
        )
        .unwrap();
    }
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.open_library();
    ui.choose(&mut r, "All books").unwrap();
    ui.choose(&mut r, "Book 6").unwrap();
    assert!(ui.is_opening());
    assert_eq!(ui.home(&mut r).unwrap(), Effect::Unchanged);
    assert_eq!(ui.adjust_brightness(&mut r, 3).unwrap(), Effect::Unchanged);
    assert!(!ui.take_light_request());
    while ui.is_opening() {
        ui.poll_open(&mut r);
    }
    assert!(!ui.is_open());
    let start = r.position();
    r.dispatch(Action::Next).unwrap();
    let second = r.position();
    assert_ne!(start, second);
    r.dispatch(Action::Chapter(0)).unwrap();
    ui.focus_line = Some(0);
    ui.edge_back(&mut r).unwrap();
    assert!(ui.focus_line.is_none());
    assert_eq!(r.position(), start);
    ui.edge_back(&mut r).unwrap();
    assert_eq!(r.position(), second);
    assert_eq!(ui.back(&mut r).unwrap(), Effect::Unchanged);
    ui.select(&mut r).unwrap();
    ui.choose(&mut r, "Frontlight").unwrap();
    ui.edge_back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Root) && ui.reading_tools);
    ui.edge_back(&mut r).unwrap();
    assert!(!ui.is_open());
    ui.edge_back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Books));
    assert_eq!(ui.selected, 6);
    assert!(ui.entries(&r)[ui.selected].0.starts_with("Book 6"));
    assert_eq!(r.position(), second);
    ui.edge_back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Library));
}

#[test]
fn home_discards_unsent_device_input() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().to_owned(), 32)
        .unwrap();
    ui.set_device_view(
        "Wi-Fi",
        vec![DeviceRow {
            label: "Password".into(),
            kind: DeviceRowKind::Text {
                value: String::new(),
                secret: true,
                limit: 32,
            },
        }],
    )
    .unwrap();
    ui.select(&mut r).unwrap();
    ui.type_char('x');
    assert!(!ui.device_text.is_empty());
    assert_eq!(ui.home(&mut r).unwrap(), Effect::Redraw);
    assert!(ui.device_text.is_empty() && ui.device_rows.is_empty());
    assert!(ui.take_device_event().is_none());
    assert!(ui.home_active(&r) && !ui.reading_tools);
    assert_eq!(ui.home(&mut r).unwrap(), Effect::Unchanged);
}

#[test]
fn only_an_explicit_home_gesture_during_a_scan_changes_its_destination() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().to_owned(), 32)
        .unwrap();
    ui.open_library();
    ui.rescan_library().unwrap();
    ui.home(&mut r).unwrap();
    assert!(ui.is_scanning());
    while ui.is_scanning() {
        ui.poll_scan();
    }
    assert!(ui.home_active(&r));
    // Refresh started on Home normally opens the library. A previous
    // gesture must not change that. Back can still cancel a later scan.
    ui.activate(&mut r, Command::Rescan).unwrap();
    while ui.is_scanning() {
        ui.poll_scan();
    }
    assert!(ui.panel == Some(Panel::Library));
    ui.rescan_library().unwrap();
    ui.edge_back(&mut r).unwrap();
    assert!(!ui.is_scanning());
    assert!(ui.panel == Some(Panel::Library));
}

#[test]
fn edge_back_uses_home_after_the_library_has_been_replaced() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Old.txt"), "Old").unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().to_owned(), 32)
        .unwrap();
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.open_library();
    ui.choose(&mut r, "All books").unwrap();
    ui.choose(&mut r, "Old").unwrap();
    while ui.is_opening() {
        ui.poll_open(&mut r);
    }
    assert!(ui.book_origin.is_some());
    ui.set_library(Library::default());
    ui.edge_back(&mut r).unwrap();
    assert!(ui.home_active(&r) && !ui.reading_tools);
    ui.edge_back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Recent));
    ui.edge_back(&mut r).unwrap();
    assert!(ui.home_active(&r));
    ui.back(&mut r).unwrap();
    assert!(!ui.is_open());
    ui.select(&mut r).unwrap();
    assert!(ui.reading_tools);
    ui.home(&mut r).unwrap();
    assert!(ui.home_active(&r) && !ui.reading_tools);
}

#[test]
fn brightness_edge_clamps_keeps_warmth_and_only_redraws_the_light_panel() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    r.state.frontlight.warmth = 7;
    let start = r.position();
    for (steps, expected, changed) in [
        (3, 3, true),
        (10, 10, true),
        (1, 10, false),
        (-4, 6, true),
        (-10, 0, true),
        (-1, 0, false),
    ] {
        assert_eq!(
            ui.adjust_brightness(&mut r, steps).unwrap(),
            Effect::Unchanged
        );
        assert_eq!(ui.take_light_request(), changed);
        assert_eq!(r.state.frontlight.brightness, expected);
        assert_eq!(r.state.frontlight.warmth, 7);
        assert_eq!(r.position(), start);
        assert!(!ui.is_open());
    }
    ui.gesture(&mut r, Gesture::Switch).unwrap();
    assert_eq!(r.state.frontlight.brightness, 6);
    assert!(ui.take_light_request());
    ui.open_library();
    assert_eq!(ui.adjust_brightness(&mut r, 2).unwrap(), Effect::Unchanged);
    assert!(ui.panel == Some(Panel::Library));
    assert!(ui.take_light_request());
    ui.open();
    ui.choose(&mut r, "Frontlight").unwrap();
    assert_eq!(ui.adjust_brightness(&mut r, -3).unwrap(), Effect::Redraw);
    assert!(ui.take_light_request());
    assert_eq!(r.state.frontlight.brightness, 5);
    assert!(ui.entries(&r).iter().any(|row| row.0 == "Brightness 5"));
}

#[test]
fn warmth_edge_preserves_brightness_and_only_redraws_the_light_panel() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    let start = r.position();
    r.state.frontlight.set_brightness(7);
    r.state.frontlight.warmth = 6;
    for (steps, expected, changed) in [
        (2, 8, true),
        (10, 9, true),
        (1, 9, false),
        (-3, 6, true),
        (-10, 0, true),
        (-1, 0, false),
    ] {
        assert_eq!(ui.adjust_warmth(&mut r, steps).unwrap(), Effect::Unchanged);
        assert_eq!(ui.take_light_request(), changed);
        assert_eq!(r.state.frontlight.warmth, expected);
        assert_eq!(r.state.frontlight.brightness, 7);
        assert_eq!(r.state.frontlight.resume, 0);
        assert_eq!(r.position(), start);
        assert!(!ui.is_open());
    }
    ui.open_library();
    assert_eq!(ui.adjust_warmth(&mut r, 3).unwrap(), Effect::Unchanged);
    assert!(ui.panel == Some(Panel::Library));
    assert!(ui.take_light_request());
    ui.open();
    ui.choose(&mut r, "Frontlight").unwrap();
    assert_eq!(ui.adjust_warmth(&mut r, 2).unwrap(), Effect::Redraw);
    assert!(ui.take_light_request());
    assert!(ui.entries(&r).iter().any(|row| row.0 == "Warmth 5"));
}

#[test]
fn warmth_edge_while_off_preserves_the_level_for_the_next_switch_on() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    r.state.frontlight.set_brightness(8);
    ui.gesture(&mut r, Gesture::Switch).unwrap();
    assert!(ui.take_light_request());
    let previous = r.state.frontlight.warmth;
    assert_eq!(ui.adjust_warmth(&mut r, -2).unwrap(), Effect::Unchanged);
    assert!(ui.take_light_request());
    assert_eq!(r.state.frontlight.brightness, 0);
    assert_eq!(r.state.frontlight.resume, 8);
    ui.gesture(&mut r, Gesture::Switch).unwrap();
    assert_eq!(r.state.frontlight.brightness, 8);
    assert_eq!(r.state.frontlight.warmth, previous - 2);
}

#[test]
fn device_confirmation_selects_the_action_after_instructions() {
    let mut reader = reader();
    for (width, height) in [(480, 800), (800, 480)] {
        reader.state.layout.width = width;
        reader.state.layout.height = height;
        let mut ui = ReaderUi::default();
        let mut rows = vec![
            DeviceRow {
                label: "Info".into(),
                kind: DeviceRowKind::Info
            };
            3
        ];
        rows.push(DeviceRow {
            label: "Connect".into(),
            kind: DeviceRowKind::Action,
        });
        ui.set_device_view("USB", rows).unwrap();
        assert_eq!(ui.take_device_event(), None);
        ui.select(&mut reader).unwrap();
        assert_eq!(ui.take_device_event(), Some(DeviceEvent::Activate(3)));
    }
}

#[test]
fn usb_handoff_is_static_readable_and_fits_both_picco_orientations() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    for (width, height) in [(480, 800), (800, 480)] {
        reader.state.layout.width = width;
        reader.state.layout.height = height;
        for language in Language::ALL {
            ui.set_language(language);
            for levels in [2, 4] {
                let pixels = ui.render_usb_storage(&reader, levels).unwrap();
                assert_eq!(pixels.len(), (width * height) as usize);
                assert!(pixels.contains(&0));
                assert!(pixels.chunks_exact(width as usize).all(|line| {
                    line[..12]
                        .iter()
                        .chain(&line[line.len() - 12..])
                        .all(|p| *p == 255)
                }));
            }
        }
    }
}

#[test]
fn home_header_keeps_actions_clear_of_the_wordmark_at_full_charge() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().into(), 256).unwrap();
    ui.set_sleep_available(true);
    ui.set_catalog_available(true);
    ui.set_battery(Some(100));
    ui.set_device_status("100%");
    ui.open();
    let pixels = ui.render(&mut reader, 2).unwrap();
    for row in pixels.as_chunks::<480>().0.iter().take(76) {
        assert!(row[202..220].iter().all(|&p| p == 255));
    }
    for cx in [233, 287, 341] {
        let rows = pixels.as_chunks::<480>().0.iter().take(76);
        assert!(rows.clone().any(|row| row[cx - 12..cx + 12].contains(&0)));
        for row in rows {
            assert!(row[cx - 27..cx - 12].iter().all(|&p| p == 255));
            assert!(row[cx + 12..cx + 27].iter().all(|&p| p == 255));
        }
    }
    ui.tap(&mut reader, 341, 38).unwrap();
    assert!(ui.is_editing());
}

#[test]
fn opds_home_shelf_and_russian_search_share_touch_and_button_actions() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().into(), 256).unwrap();
    ui.set_language(Language::Russian);
    ui.set_sleep_available(true);
    ui.set_battery(Some(100));
    ui.set_catalog_available(true);
    ui.open();
    assert_eq!(ui.entries(&reader)[7].0, "Каталоги OPDS");
    ui.tap(&mut reader, 233, 38).unwrap();
    assert!(ui.is_scanning());
    ui.back(&mut reader).unwrap();
    ui.tap(&mut reader, 90, 740).unwrap();
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Open));
    ui.set_catalog_view("Каталоги OPDS", &["Источник\nЛокальная\rбиблиотека".into()])
        .unwrap();
    assert_eq!(ui.entries(&reader)[0].0, "Источник\nЛокальнаябиблиотека");
    let mut rows = vec!["Название\nАвтор".to_owned(); 256];
    rows[255] = "Последний том\nАвтор".into();
    ui.set_catalog_rows(&rows).unwrap();
    assert!(matches!(ui.rows(&reader), Menu::Catalog(_)));
    ui.set_catalog_position(255);
    assert!(ui.render(&mut reader, 4).unwrap().contains(&0));
    ui.select(&mut reader).unwrap();
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Activate(255)));
    ui.open_catalog_search();
    ui.tap(&mut reader, 60, 750).unwrap();
    ui.open_catalog_search();
    ui.tap(&mut reader, 160, 750).unwrap();
    ui.type_char('ж');
    assert_eq!(ui.query(), "ёж");
    ui.tap(&mut reader, 450, 750).unwrap();
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Search));
    ui.set_catalog_busy(true);
    ui.tap(&mut reader, 10, 45).unwrap();
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Back));
}

#[test]
fn opds_url_editor_defaults_to_latin_and_submission_is_separate_from_search() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.open_catalog_url("https://");
    assert!(ui.is_catalog_open() && ui.is_editing());
    ui.tap(&mut reader, 48, 590).unwrap();
    assert_eq!(ui.query(), "https://a");
    for c in "bc.example/".chars().chain(std::iter::repeat_n('z', 72)) {
        ui.type_char(c);
    }
    ui.tap(&mut reader, 444, 750).unwrap();
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::AddSource));
    assert_eq!(
        ui.query(),
        format!("https://abc.example/{}", "z".repeat(72))
    );
    ui.open_catalog_search();
    assert_eq!(ui.entries(&reader)[10].0, "й");
    assert!(ui.query().is_empty());
    ui.open_catalog_url("https://");
    ui.open_library();
    ui.choose(&mut reader, "Поиск").unwrap();
    assert_eq!(ui.entries(&reader)[10].0, "й");
}

#[test]
fn opds_download_keeps_the_result_screen_during_refresh_open_cancel_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("example.fb2.zip");
    std::fs::write(
        &path,
        include_bytes!("../../../../tests/fixtures/russian.fb2.zip"),
    )
    .unwrap();
    let mut reader = reader();
    let original = reader.document.metadata.id.clone();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().into(), 64).unwrap();
    ui.set_catalog_view("Downloaded", &["Open".into(), "Catalog".into()])
        .unwrap();
    ui.rescan_after_download().unwrap();
    assert!(ui.is_scanning() && !ui.is_busy());
    ui.tap(&mut reader, 150, 150).unwrap();
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Activate(0)));
    ui.open_download(path.clone()).unwrap();
    assert_eq!(ui.opening_path(), Some(path.as_path()));
    ui.back(&mut reader).unwrap();
    assert!(!ui.is_opening());
    assert!(ui.is_catalog_open() && ui.is_scanning());
    ui.open_download(path.clone()).unwrap();
    while ui.is_opening() {
        assert_eq!(ui.poll_scan(), Effect::Unchanged);
        ui.poll_open(&mut reader);
    }
    assert_ne!(reader.document.metadata.id, original);
    assert!(!ui.is_open() && ui.is_scanning());
    while ui.is_scanning() {
        assert_eq!(ui.poll_scan(), Effect::Unchanged);
    }
    assert_eq!(ui.library.entries.len(), 1);
    ui.edge_back(&mut reader).unwrap();
    assert!(ui.is_catalog_open());
    assert_eq!(ui.catalog_position(), Some(0));
    ui.open_download(dir.path().join("missing.fb2")).unwrap();
    ui.poll_open(&mut reader);
    assert!(ui.is_catalog_open());
    assert!(ui.error_message().is_some());
}

#[test]
fn consecutive_downloads_and_catalog_back_preserve_scan_and_focus() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.path().into(), 32).unwrap();
    let rows = ["Open".into(), "Back".into()];
    for name in ["first.txt", "second.txt"] {
        std::fs::write(dir.path().join(name), name).unwrap();
        ui.set_catalog_view("Saved", &rows).unwrap();
        ui.rescan_after_download().unwrap();
        assert!(ui.is_scanning());
        ui.edge_back(&mut r).unwrap();
        assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Back));
        assert!(ui.is_scanning());
        ui.set_catalog_view("Collection", &rows).unwrap();
        ui.turn(&mut r, true).unwrap();
        assert_eq!(ui.catalog_position(), Some(1));
        ui.set_catalog_busy(true);
        assert_eq!(ui.home(&mut r).unwrap(), Effect::Unchanged);
        ui.back(&mut r).unwrap();
        assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Back));
        ui.set_catalog_busy(false);
        assert!(ui.is_scanning());
    }
    while ui.is_scanning() {
        assert_eq!(ui.poll_scan(), Effect::Unchanged);
    }
    assert_eq!(ui.catalog_position(), Some(1));
    assert_eq!(ui.library.entries.len(), 2);
    assert_eq!(
        Library::load_cached(dir.path(), 32).unwrap().entries.len(),
        2
    );
}

#[test]
fn service_messages_are_localized_only_for_display() {
    let reader = reader();
    let mut ui = ReaderUi::default();
    ui.set_kosync_view("Connecting", true);
    ui.set_language(Language::Russian);
    assert_eq!(ui.kosync_status(), Some("Connecting"));
    assert_eq!(ui.entries(&reader)[0].0, "Подключение");
    ui.set_language(Language::English);
    assert_eq!(ui.entries(&reader)[0].0, "Connecting");
    assert_eq!(
        Language::Russian.service_status("Address: 127.0.0.1"),
        "Адрес: 127.0.0.1"
    );
    assert_eq!(
        Language::Russian.service_status("example.org/Ready"),
        "example.org/Ready"
    );
}

#[test]
fn language_choice_applies_immediately_and_survives_desktop_and_card_restarts() {
    use crate::{journal::StateJournal, state::ReaderState};
    let mut r = reader();
    let mut ui = ReaderUi::default();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("reader.json");
    r.state.save(&path).unwrap();
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("ui_language")
    );
    assert_eq!(ReaderState::load(&path).unwrap().ui_language, None);
    r.state.layout.hyphenation = Hyphenation::French;
    for (settings, language, chosen, expected) in [
        ("Settings", "Language", "Русский", Language::Russian),
        ("Настройки", "Язык", "Қазақша", Language::Kazakh),
        ("Баптаулар", "Тіл", "English", Language::English),
    ] {
        ui.choose(&mut r, settings).unwrap();
        ui.choose(&mut r, language).unwrap();
        assert_eq!(ui.entries(&r).len(), Language::ALL.len());
        ui.render(&mut r, 2).unwrap();
        ui.choose(&mut r, chosen).unwrap();
        assert_eq!(ui.language(), expected);
        assert_eq!(r.state.layout.hyphenation, Hyphenation::French);
        assert_eq!(r.state.ui_language, Some(expected));
        assert!(ui.entries(&r)[0].0.contains(chosen));
        assert!(ui.entries(&r)[0].0.starts_with(expected.labels().language));
        r.state.save(&path).unwrap();
        let saved = ReaderState::load(&path).unwrap();
        assert_eq!(saved.ui_language, Some(expected));
        StateJournal::open(root.path())
            .unwrap()
            .0
            .save(&saved)
            .unwrap();
        assert_eq!(
            StateJournal::open(root.path()).unwrap().1.ui_language,
            Some(expected)
        );
        ui.back(&mut r).unwrap();
    }
}

#[test]
fn russian_menu_respects_the_book_language_setting_and_external_text() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.open();
    let english = ui.render(&mut reader, 4).unwrap();
    ui.set_language(Language::Russian);
    assert_ne!(ui.render(&mut reader, 4).unwrap(), english);
    ui.choose(&mut reader, "Оформление текста").unwrap();
    let entries = ui.entries(&reader);
    assert_eq!(entries[1].0, "Межстрочный интервал 1,35");
    assert_eq!(entries[5].0, "Переносы: по языку книги");
    assert_eq!(reader.state.layout.hyphenation, Hyphenation::Book);
    reader.state.layout.hyphenation = Hyphenation::Russian;
    assert_eq!(ui.entries(&reader)[5].0, "Переносы: русский");
    ui.set_catalog_view("Каталог", &["Search".into()]).unwrap();
    assert_eq!(ui.entries(&reader)[0].0, "Search");
}

#[test]
fn opening_a_library_book_reports_its_path_and_wait_message_before_the_first_poll() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Сборник.FB2.ZIP");
    std::fs::write(
        &path,
        include_bytes!("../../../../tests/fixtures/russian.fb2.zip"),
    )
    .unwrap();
    let path = path.canonicalize().unwrap();
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(Library::scan_cached(dir.path(), 8).unwrap());
    ui.open_library();
    ui.choose(&mut reader, "Все книги").unwrap();
    let list = ui.render(&mut reader, 2).unwrap();
    for cached in [false, true] {
        if cached {
            ui.configure_library_scan(dir.path().into(), 8).unwrap();
        }
        ui.choose(&mut reader, "Елка").unwrap();
        assert_eq!(ui.opening_path(), Some(path.as_path()));
        let waiting = ui.render(&mut reader, 2).unwrap();
        // The heading changes even outside the top-right hourglass.
        assert!((0..100).any(|row| {
            let start = row * 480;
            list[start..start + 400] != waiting[start..start + 400]
        }));
        assert_eq!(reader.document.metadata.title, "Книга");
        ui.back(&mut reader).unwrap();
        assert_eq!(ui.opening_path(), None);
        assert_eq!(ui.render(&mut reader, 2).unwrap(), list);
    }
}

#[test]
fn library_errors_follow_the_selected_language() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.choose(&mut reader, "Library").unwrap();
    ui.choose(&mut reader, "Rescan folder").unwrap();
    assert_eq!(
        ui.error_message(),
        Some("document: No library folder configured")
    );
    ui.set_language(Language::Russian);
    ui.choose(&mut reader, "Обновить библиотеку").unwrap();
    assert_eq!(ui.error_message(), Some("Папка библиотеки не задана"));
}

#[test]
fn russian_search_matches_cyrillic_typing_and_touch_without_changing_the_filename() {
    let books = tempfile::tempdir().unwrap();
    let original = books.path().join("Ёжик в тумане.txt");
    std::fs::write(&original, "Жил-был ёжик.").unwrap();
    std::fs::write(books.path().join("Туман.txt"), "Другая книга.").unwrap();
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(Library::scan(books.path()).unwrap());
    ui.choose(&mut reader, "Библиотека").unwrap();
    ui.choose(&mut reader, "Поиск").unwrap();
    ui.tap(&mut reader, 160, 750).unwrap(); // ё
    ui.tap(&mut reader, 30, 670).unwrap(); // Shift
    ui.tap(&mut reader, 399, 590).unwrap(); // Ж
    ui.type_char('и');
    ui.type_char('к');
    ui.type_char('е');
    ui.type_char('\u{308}');
    ui.choose(&mut reader, "Стереть").unwrap();
    assert_eq!(ui.query(), "ёЖик");
    ui.choose(&mut reader, "Найти").unwrap();
    let entries = ui.entries(&reader);
    assert_eq!(entries.len(), 1);
    let Command::Book(index) = entries[0].1 else {
        panic!("expected a book");
    };
    assert_eq!(ui.library.entries[index].path, original);
    ui.back(&mut reader).unwrap();
    assert!(ui.is_editing());
    for _ in 0..4 {
        ui.delete_char();
    }
    for c in "ЕЖИК".chars() {
        ui.type_char(c);
    }
    ui.submit_search();
    assert_eq!(ui.entries(&reader)[0].0, "Ёжик в тумане");
}

#[test]
fn keyboard_switches_scripts_and_shifts_just_the_next_letter() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.open_catalog_search();
    for key in [
        "я", "Shift", "Я", "ё", "EN", "a", "Shift", "Z", "0", "?123", "@", "ABC", "q",
    ] {
        ui.choose(&mut reader, key).unwrap();
    }
    assert_eq!(ui.query(), "яЯёaZ0@q");
    ui.tap(&mut reader, 100, 750).unwrap(); // KK
    ui.tap(&mut reader, 100, 750).unwrap(); // RU
    ui.tap(&mut reader, 20, 500).unwrap(); // й
    ui.set_language(Language::English);
    ui.tap(&mut reader, 20, 500).unwrap(); // q
    assert_eq!(ui.query(), "яЯёaZ0@qйq");
}

#[test]
fn kazakh_keyboard_covers_all_letters_numbers_and_script_changes() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Kazakh);
    ui.open_catalog_search();
    let mut expected = String::new();
    for c in "әғқңөұүһі".chars() {
        let uppercase = c.to_uppercase().to_string();
        for key in [c.to_string(), "Shift".to_string(), uppercase.clone()] {
            ui.choose(&mut r, &key).unwrap();
        }
        expected.push(c);
        expected.push_str(&uppercase);
    }
    for key in ["?123", "5", "АӘБ", "ө", "RU", "ё", "EN", "q", "KK", "і"] {
        ui.choose(&mut r, key).unwrap();
    }
    assert_eq!(ui.query(), format!("{expected}5өёqі"));
    assert_eq!(ui.language(), Language::Kazakh);
    ui.render(&mut r, 2).unwrap();
}

#[test]
fn device_password_starts_in_latin_and_is_hidden_until_explicitly_shown() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_device_view(
        "Моя сеть",
        vec![DeviceRow {
            label: "Пароль".into(),
            kind: DeviceRowKind::Text {
                value: "previous".into(),
                secret: true,
                limit: 63,
            },
        }],
    )
    .unwrap();
    ui.select(&mut r).unwrap();
    for key in ["Shift", "P", "a", "s", "s", "5", "?123", "!"] {
        ui.choose(&mut r, key).unwrap();
    }
    assert_eq!(ui.query(), "Pass5!");
    let hidden = ui.render(&mut r, 2).unwrap();
    ui.device_text = "abcdef".into();
    assert!(ui.render(&mut r, 2).unwrap() == hidden);
    ui.tap(&mut r, 110, 336).unwrap();
    assert!(ui.keyboard.reveal);
    let visible = ui.render(&mut r, 2).unwrap();
    ui.device_text = "Pass5!".into();
    assert!(ui.render(&mut r, 2).unwrap() != visible);
    ui.back(&mut r).unwrap();
    ui.select(&mut r).unwrap();
    assert!(!ui.keyboard.reveal);
    assert!(ui.query().is_empty());
}

#[test]
fn url_shortcuts_keep_the_host_and_name_uses_the_local_alphabet() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.open_catalog_url("https://");
    for key in [
        "http://", "192.168.", "1", ".", "9", ":", "8", "0", "/opds", "https://",
    ] {
        ui.choose(&mut r, key).unwrap();
    }
    assert_eq!(ui.query(), "https://192.168.1.9:80/opds");
    ui.open_catalog_name("Дом");
    ui.choose(&mut r, "а").unwrap();
    ui.choose(&mut r, "Готово").unwrap();
    assert_eq!(ui.query(), "Дома");
    assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::SetName));
}

#[test]
fn library_groups_multi_author_books_and_sorts_numeric_series() {
    let dir = tempfile::tempdir().unwrap();
    for (num, title, series) in [("10", "Апрель", "Озёра"), ("2", "Январь", "ОЗЕРА")]
    {
        std::fs::write(dir.path().join(format!("{num}.fb2")), format!(r#"<FictionBook>
          <description><title-info><genre>sf_fantasy</genre><genre>sf_horror</genre>
          <author><first-name>Яна</first-name><last-name>Ильина</last-name></author>
          <author><nickname>Нина</nickname></author><book-title>{title}</book-title>
          <sequence name="{series}" number="{num}"/><sequence name="Мир"/></title-info></description>
          <body><section><p>Текст.</p></section></body></FictionBook>"#)).unwrap();
    }
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    let library = Library::scan_cached(dir.path(), 256).unwrap();
    assert!(library.entries[0].matches_key("үрей"));
    ui.set_library(library);
    ui.set_library(Library::load_cached(dir.path(), 256).unwrap());
    ui.open_library();
    ui.choose(&mut r, "Серии").unwrap();
    assert_eq!(ui.entries(&r).len(), 2);
    ui.choose(&mut r, "Озёра").unwrap();
    let rows = ui.entries(&r);
    assert!(rows[0].0.starts_with("2. Январь"));
    assert!(rows[1].0.starts_with("10. Апрель"));
    ui.render(&mut r, 4).unwrap();
    ui.back(&mut r).unwrap();
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "Авторы").unwrap();
    assert_eq!(ui.entries(&r).len(), 2);
    ui.choose(&mut r, "Нина").unwrap();
    assert_eq!(ui.entries(&r).len(), 2);
    ui.back(&mut r).unwrap();
    ui.back(&mut r).unwrap();
    ui.choose(&mut r, "Жанры").unwrap();
    ui.choose(&mut r, "Фэнтези").unwrap();
    assert_eq!(ui.entries(&r).len(), 2);
    ui.set_library(Library::default());
    assert!(ui.entries(&r).is_empty());
    ui.render(&mut r, 4).unwrap();
}

#[test]
fn genre_groups_count_unique_books_and_keep_untagged_last() {
    let dir = tempfile::tempdir().unwrap();
    for title in ["А", "Б", "В", "Г"] {
        std::fs::write(dir.path().join(format!("{title}.txt")), title).unwrap();
    }
    let mut library = Library::scan(dir.path()).unwrap();
    library.entries[0].metadata.tags.genres =
        ["sf_fantasy", "sf_horror", "sf_fantasy", "unrecognised"]
            .map(String::from)
            .into();
    library.entries[1].metadata.tags.genres =
        vec!["  ".into(), "unrecognised".into(), "без жанра".into()];
    library.entries[2].metadata.tags.genres = vec!["sf_fantasy".into()];
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(library);
    ui.open_library();
    ui.choose(&mut r, "Жанры").unwrap();
    let labels: Vec<_> = ui.entries(&r).into_iter().map(|row| row.0).collect();
    assert_eq!(
        labels,
        ["Ужасы и мистика (1)", "Фэнтези (2)", "Без жанра (2)"]
    );
    assert_eq!(ui.genre_counts(), (2, 2));
    ui.tap(&mut r, 240, 350).unwrap();
    assert_eq!(ui.entries(&r).len(), 2);
    assert_eq!(ui.entries(&r)[0].0, "Б");
    assert_eq!(ui.entries(&r)[1].0, "Г");
    ui.render(&mut r, 2).unwrap();
}

#[test]
fn book_filters_follow_merged_series_and_rebind_to_a_new_library_order() {
    let dir = tempfile::tempdir().unwrap();
    let write = |title: &str, series: &str, number: u32, genre: &str| {
        let xml = format!(
            r#"<FictionBook><description><title-info><genre>{genre}</genre>
             <author><first-name>Яна</first-name><last-name>Ильина</last-name></author>
             <book-title>{title}</book-title><sequence name="{series}" number="{number}"/>
             </title-info></description><body><p>{title}.</p></body></FictionBook>"#
        );
        std::fs::write(dir.path().join(format!("{title}.fb2")), xml).unwrap();
    };
    write("Луна", "Мир: Полёт", 10, "sf_fantasy");
    write("Солнце", "Полет", 1, "sf_fantasy");
    write("Облако", "Полет", 2, "sf_horror");
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.open_library();
    for text in [
        "Все книги",
        "Жанр",
        "Фэнтези (2)",
        "Серия",
        "Мир: Полёт (2)",
    ] {
        ui.choose(&mut r, text).unwrap();
    }
    assert!(ui.entries(&r)[0].0.starts_with("Солнце"));
    ui.turn(&mut r, true).unwrap();
    write("Апрель", "Мир: Полёт", 4, "sf_fantasy");
    write("Ветер", "Другая", 3, "sf_fantasy");
    let mut scan = Some(LibraryScan::new(dir.path(), 32).unwrap());
    while scan.is_some() {
        ui.poll_initial_library(&r, &mut scan).unwrap();
    }
    let rows = ui.entries(&r);
    assert_eq!(rows.len(), 3);
    assert!(rows[0].0.starts_with("Солнце"));
    assert!(rows[ui.selected].0.starts_with("Луна"));
    ui.choose(&mut r, "Жанр").unwrap();
    assert!(ui.filter_selected(Kind::Genres, ui.selected));
    ui.choose(&mut r, "Все жанры (4)").unwrap();
    assert_eq!(ui.entries(&r).len(), 4);
    ui.choose(&mut r, "Название").unwrap();
    assert!(ui.entries(&r)[0].0.starts_with("Апрель"));
    ui.choose(&mut r, "Том").unwrap();
    assert!(ui.entries(&r)[0].0.starts_with("Солнце"));
    ui.choose(&mut r, "Том").unwrap();
    assert!(ui.entries(&r)[0].0.starts_with("Луна"));
}

#[test]
fn volume_tab_uses_the_selected_series_and_restores_the_previous_tab() {
    let dir = tempfile::tempdir().unwrap();
    for (title, number) in [
        ("А", "10"),
        ("Б", "03"),
        ("В", "02.10"),
        ("Г", "02.08"),
        ("Д", "II"),
        ("Е", "2,5"),
        ("Без номера", ""),
        ("Ё. Том IV", ""),
    ] {
        let xml = format!(
            r#"<FictionBook><description><title-info>
            <book-title>{title}</book-title><sequence name="Другая" number="1"/>
            <sequence name="Мир" number="{number}"/>
            </title-info></description><body><p>{title}.</p></body></FictionBook>"#
        );
        std::fs::write(dir.path().join(format!("{title}.fb2")), xml).unwrap();
    }
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.configure_library_scan(dir.path().into(), 32).unwrap();
    ui.open_library();
    let titles = |ui: &ReaderUi, r: &Reader| {
        ui.entries(r)
            .into_iter()
            .map(|row| row.0)
            .collect::<Vec<_>>()
    };
    for text in ["Все книги", "Название", "Серия", "Мир"] {
        ui.choose(&mut r, text).unwrap();
    }
    assert_eq!(
        titles(&ui, &r),
        ["Д", "Г", "В", "Е", "Б", "Ё. Том IV", "А", "Без номера"]
    );
    ui.choose(&mut r, "Том").unwrap();
    let descending = titles(&ui, &r);
    assert_eq!(
        descending,
        ["А", "Ё. Том IV", "Б", "Е", "В", "Г", "Д", "Без номера"]
    );
    ui.rescan_library().unwrap();
    while ui.is_scanning() {
        ui.poll_scan();
    }
    ui.choose(&mut r, "Все книги").unwrap();
    assert_eq!(titles(&ui, &r), descending);
    ui.choose(&mut r, "Серия").unwrap();
    ui.choose(&mut r, "Все серии").unwrap();
    assert!(ui.book_list.tab == shelves::Tab::Title && ui.book_list.reversed);
    assert_eq!(ui.book_list.tabs().len(), 3);
}

#[test]
fn changing_a_book_genre_removes_it_from_the_current_filter() {
    let dir = tempfile::tempdir().unwrap();
    for title in ["Ветер", "Снег"] {
        std::fs::write(dir.path().join(format!("{title}.txt")), title).unwrap();
    }
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.configure_library_scan(dir.path().into(), 32).unwrap();
    ui.set_library(Library::scan_cached(dir.path(), 32).unwrap());
    ui.open_library();
    for text in ["Все книги", "Жанр", "Без жанра (2)"] {
        ui.choose(&mut r, text).unwrap();
    }
    ui.tap(&mut r, 440, 205).unwrap();
    ui.tap(&mut r, 390, 165).unwrap();
    assert!(ui.is_editing());
    for ch in "Драма".chars() {
        ui.type_char(ch);
    }
    ui.submit_edit(&mut r);
    assert!(ui.book_list.details.is_none());
    let rows = ui.entries(&r);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[ui.selected].0, "Снег");
    ui.choose(&mut r, "Жанр").unwrap();
    ui.choose(&mut r, "Драма (1)").unwrap();
    assert_eq!(ui.entries(&r)[ui.selected].0, "Ветер");
}

#[test]
fn untagged_library_still_opens_books_from_genres() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Story.txt");
    std::fs::write(&path, "A short story.").unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.open_library();
    ui.choose(&mut r, "Genres").unwrap();
    assert_eq!(ui.entries(&r)[0].0, "No genre (1)");
    assert_eq!(ui.genre_counts(), (0, 1));
    ui.tap(&mut r, 240, 150).unwrap();
    ui.tap(&mut r, 240, 150).unwrap();
    assert_eq!(ui.opening_path(), Some(path.as_path()));
}

#[test]
fn editing_genres_moves_the_selected_book_and_empty_input_restores_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Ветер.txt");
    std::fs::write(&path, "Ветер крепчал.").unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.configure_library_scan(dir.path().into(), 64).unwrap();
    ui.set_library(Library::scan_cached(dir.path(), 64).unwrap());
    ui.open_library();
    ui.choose(&mut r, "Жанры").unwrap();
    ui.choose(&mut r, "Без жанра").unwrap();
    ui.tap(&mut r, 440, 150).unwrap(); // details
    ui.tap(&mut r, 390, 165).unwrap(); // genre heading
    assert!(ui.is_editing());
    for c in "Фэнтези, Приключения, фэнтези".chars() {
        ui.type_char(c);
    }
    ui.choose(&mut r, "Готово").unwrap();
    assert!(!ui.is_editing());
    assert!(ui.book_list.details.is_some());
    assert_eq!(ui.genre_counts(), (1, 0));
    ui.back(&mut r).unwrap();
    assert_eq!(ui.entries(&r)[0].0, "Ветер");
    ui.back(&mut r).unwrap();
    assert_eq!(ui.entries(&r).len(), 2);
    ui.set_library(Library::load_cached(dir.path(), 64).unwrap());
    ui.choose(&mut r, "Фэнтези").unwrap();
    ui.tap(&mut r, 440, 150).unwrap();
    ui.tap(&mut r, 390, 165).unwrap();
    assert_eq!(ui.query(), "Фэнтези, Приключения");
    ui.delete_char();
    ui.back(&mut r).unwrap(); // discard
    ui.tap(&mut r, 390, 165).unwrap();
    assert_eq!(ui.query(), "Фэнтези, Приключения");
    while !ui.query().is_empty() {
        ui.delete_char();
    }
    ui.submit_edit(&mut r);
    assert_eq!(ui.genre_counts(), (0, 1));
    ui.tap(&mut r, 430, 38).unwrap();
    assert_eq!(ui.opening_path(), Some(path.as_path()));
}

#[test]
fn genre_editor_keeps_raw_codes_search_and_foreign_files_safe() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Остров.fb2");
    let xml = r#"<FictionBook><description><title-info><book-title>Остров</book-title>
        <genre>sf_fantasy</genre></title-info></description>
        <body><section><p>Земля.</p></section></body></FictionBook>"#;
    std::fs::write(&file, xml).unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.configure_library_scan(dir.path().into(), 64).unwrap();
    ui.set_library(Library::scan_cached(dir.path(), 64).unwrap());
    ui.open_library();
    ui.choose(&mut r, "Поиск").unwrap();
    for c in "Фэнтези".chars() {
        ui.type_char(c);
    }
    ui.submit_edit(&mut r);
    ui.tap(&mut r, 440, 150).unwrap();
    ui.tap(&mut r, 390, 165).unwrap();
    assert!(ui.is_editing());
    let foreign = dir.path().join("custom-genres.tsv");
    std::fs::write(&foreign, "My data").unwrap();
    for c in ", Драма".chars() {
        ui.type_char(c);
    }
    ui.submit_edit(&mut r);
    assert!(ui.is_editing() && ui.error_message().is_some());
    assert_eq!(std::fs::read_to_string(&foreign).unwrap(), "My data");
    assert_eq!(ui.query(), "Фэнтези, Драма");
    std::fs::rename(&foreign, dir.path().join("other.tsv")).unwrap();
    ui.submit_edit(&mut r);
    assert_eq!(
        ui.library.entries[0].metadata.tags.genres,
        ["sf_fantasy", "Драма"]
    );
    assert_eq!(ui.query(), "Фэнтези");
    ui.tap(&mut r, 390, 165).unwrap();
    while !ui.query().is_empty() {
        ui.delete_char();
    }
    for c in "Драма".chars() {
        ui.type_char(c);
    }
    ui.submit_edit(&mut r);
    assert_eq!(ui.query(), "Фэнтези");
    assert!(ui.entries(&r).is_empty() && ui.book_list.details.is_none());
    assert_eq!(std::fs::read_to_string(file).unwrap(), xml);
}

#[test]
fn refresh_reuses_catalog_and_exports_from_the_library_menu() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Сказка.txt"), "Жила-была лиса.").unwrap();
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.configure_library_scan(dir.path().into(), 256).unwrap();
    ui.open_library();
    for hits in [0, 1] {
        ui.choose(&mut r, "Обновить библиотеку").unwrap();
        while ui.is_scanning() {
            ui.poll_scan();
        }
        let (count, reused, _) = ui.scan_stats();
        assert_eq!((count, reused), (1, hits));
    }
    ui.choose(&mut r, "Обновить INPX").unwrap();
    assert!(dir.path().join("folioink.inpx").is_file());
    ui.choose(&mut r, "Полная проверка").unwrap();
    assert!(ui.is_scanning());
}

#[test]
fn library_merges_unique_series_aliases_and_orders_roman_and_arabic_volumes() {
    let dir = tempfile::tempdir().unwrap();
    for (suffix, author, series) in [
        ("I", "Мария", "Мир: Полёт"),
        ("II", "Мария Анна", "Полет"),
        ("3", "Мария", "Полет"),
        ("IV", "Мария", "Полёт"),
        ("V", "Кира", "Пустыня: Пески"),
        ("VI", "Нина", "Пески"),
    ] {
        let xml = format!(
            r#"<FictionBook><description><title-info>
            <author><first-name>{author}</first-name><last-name>Ильина</last-name></author>
            <book-title>Омнибус. Том {suffix}</book-title><sequence name="{series}"/>
            </title-info></description><body><p>Пример.</p></body></FictionBook>"#
        );
        std::fs::write(dir.path().join(format!("{suffix}.fb2")), xml).unwrap();
    }
    let mut r = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.open_library();
    ui.choose(&mut r, "Серии").unwrap();
    assert_eq!(ui.entries(&r).len(), 3);
    ui.choose(&mut r, "Мир: Полёт").unwrap();
    let volumes: Vec<_> = ui
        .entries(&r)
        .into_iter()
        .map(|(s, _)| s.split(" - ").next().unwrap().to_string())
        .collect();
    assert_eq!(
        volumes,
        [
            "Омнибус. Том I",
            "Омнибус. Том II",
            "Омнибус. Том 3",
            "Омнибус. Том IV"
        ]
    );
}

#[test]
fn shelf_header_returns_to_reading_and_blank_rows_stay_clear() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    for language in [Language::Russian, Language::English] {
        ui.set_language(language);
        for (width, height) in [(480, 800), (800, 480), (480, 320)] {
            reader.state.layout.width = width;
            reader.state.layout.height = height;
            ui.open_library();
            ui.select(&mut reader).unwrap();
            let pixels = ui.render(&mut reader, 2).unwrap();
            assert!(pixels.iter().all(|v| matches!(v, 0 | 255)));
            let rows = crate::menu::Geometry::new(width, height).unwrap();
            let top = rows.row(1).0 + library_view::filters_height(&rows);
            let bottom = rows.row(rows.rows - 1).0;
            // The empty-state message occupies only the first book card.
            let y = top + (bottom - top) / ui.menu_items(&reader) as u32;
            assert!(
                pixels[(width * y) as usize..(width * bottom) as usize]
                    .iter()
                    .all(|&v| v == 255)
            );
            assert_eq!(ui.tap(&mut reader, width - 40, 40).unwrap(), Effect::Redraw);
            assert!(!ui.is_open());
            ui.open_library();
            ui.select(&mut reader).unwrap();
            ui.tap(&mut reader, 32, 40).unwrap();
            assert!(matches!(ui.panel, Some(Panel::Library)));
        }
    }
}

#[test]
fn large_shelf_can_jump_directly_and_step_from_the_new_page() {
    let mut reader = reader();
    let mut ui = ReaderUi::default();
    let dir = tempfile::tempdir().unwrap();
    for n in 0..65 {
        std::fs::write(dir.path().join(format!("Book {n:02}.txt")), "Readable.").unwrap();
    }
    ui.set_library(Library::scan(dir.path()).unwrap());
    ui.open_library();
    ui.select(&mut reader).unwrap();
    ui.tap(&mut reader, 240, 750).unwrap();
    assert_eq!(ui.selected, 32);
    ui.tap(&mut reader, 399, 750).unwrap();
    assert_eq!(ui.selected, 64);
    ui.tap(&mut reader, 40, 750).unwrap();
    assert_eq!(ui.selected, 60);
    ui.swipe(&mut reader, true).unwrap();
    assert_eq!(ui.selected, 64);
    let pixels = ui.render(&mut reader, 4).unwrap();
    assert!(pixels.iter().all(|v| matches!(v, 0 | 85 | 170 | 255)));
}

#[test]
fn deletion_menu_filters_external_books_but_keeps_the_original_indices() {
    let mut r = reader();
    let mut ui = ReaderUi::default();
    let entry = |path: &str| crate::state::LibraryEntry {
        path: path.into(),
        metadata: crate::state::LibraryMetadata::from_document(&r.document.metadata),
    };
    let entries = vec![
        entry("/sdcard/Сага о копье/Роман.opub"),
        entry("/sdcard/folioink/Роман.fb2"),
    ];
    ui.configure_library_scan("/sdcard/folioink".into(), 512)
        .unwrap();
    ui.set_library(Library {
        entries,
        ..Default::default()
    });
    ui.open_library();
    ui.choose(&mut r, "Delete a book").unwrap();
    let rows = ui.entries(&r);
    assert_eq!(rows.len(), 1);
    assert!(matches!(rows[0].1, Command::DeleteBook(1)));
}

#[test]
fn named_bookmarks_use_the_keyboard_and_keep_their_location() {
    let mut book = reader();
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.choose(&mut book, "Закладки").unwrap();
    ui.choose(&mut book, "Закладка с именем").unwrap();
    assert!(ui.is_editing());
    for ch in "Лес".chars() {
        ui.type_char(ch);
    }
    ui.choose(&mut book, "Готово").unwrap();
    assert!(!ui.is_open());
    let id = book.document.metadata.id.clone();
    assert_eq!(book.state.books[&id].bookmarks[0].label, "Лес");
    ui.choose(&mut book, "Закладки").unwrap();
    ui.render(&mut book, 4).unwrap();
    ui.tap(&mut book, 440, 250).unwrap();
    assert!(ui.is_editing());
    ui.type_char('A');
    ui.back(&mut book).unwrap();
    assert_eq!(book.state.books[&id].bookmarks[0].label, "Лес");
    ui.tap(&mut book, 440, 250).unwrap();
    ui.type_char('B');
    ui.choose(&mut book, "Готово").unwrap();
    let marks = &book.state.books[&id].bookmarks;
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].location, book.position());
    assert_eq!(marks[0].label, "B");
    ui.choose(&mut book, "Закладки").unwrap();
    ui.choose(&mut book, "Цитаты").unwrap();
    ui.back(&mut book).unwrap();
    ui.choose(&mut book, "B").unwrap();
    assert!(!ui.is_open());
}

#[test]
fn focus_steps_stay_on_the_page_until_its_last_line() {
    let font = include_bytes!("../../../../tests/fixtures/DejaVuSerif.ttf");
    let mut book = Reader::new(
        Document::from_text("Книга", &"Длинный текст для чтения. ".repeat(200)).unwrap(),
        Fonts::new(Font::from_bytes(font.to_vec()).unwrap()),
        Default::default(),
    )
    .unwrap();
    let mut ui = ReaderUi::default();
    let plain = ui.render(&mut book, 4).unwrap();
    book.record_position(1);
    ui.choose(&mut book, "This book").unwrap();
    ui.choose(&mut book, "Focus reading").unwrap();
    assert!(!ui.is_open());
    let first = ui.render(&mut book, 4).unwrap();
    assert_ne!(first, plain);
    assert!(ui.turns_pages());
    ui.turn(&mut book, true).unwrap();
    assert_eq!(ui.focus_line, Some(1));
    assert!(ui.focus_on_saved_page(&book));
    ui.swipe(&mut book, true).unwrap();
    assert_eq!(ui.focus_line, Some(2));
    ui.tap(&mut book, 15, 400).unwrap();
    assert_eq!(ui.focus_line, Some(1));
    ui.tap(&mut book, 240, 500).unwrap();
    assert_eq!(ui.focus_line, None);
    assert_eq!(ui.render(&mut book, 4).unwrap(), plain);
}

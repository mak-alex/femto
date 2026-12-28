use super::super::tests::reader;
use super::*;
use crate::state::{
    HomePreferences, HomeShortcut, Library, LibraryEntry, LibraryMetadata, ReaderState,
};

fn home_ui(dir: &std::path::Path) -> ReaderUi {
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(dir.into(), 256).unwrap();
    ui.set_catalog_available(true);
    ui.set_sleep_available(true);
    ui.set_battery(Some(100));
    ui.set_device_status("100%");
    ui.open();
    ui
}

#[test]
fn home_choices_survive_a_restart_and_remain_reversible() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    let mut ui = home_ui(dir.path());
    let mut r = reader();
    r.state.save(&path).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains("\"home\""));
    r.state = ReaderState::load(&path).unwrap();
    assert_eq!(r.state.home, HomePreferences::default());
    ui.set_language(Language::Russian);
    for label in [
        "Настройки",
        "Главная",
        "Вид",
        "Сейчас читаю",
        "Обложка",
        "Название",
        "Кнопка 1",
        "Игры",
    ] {
        ui.choose(&mut r, label).unwrap();
    }
    assert!(ui.panel == Some(Panel::HomeOptions));
    assert_eq!(ui.selected, 3);
    r.state.save(&path).unwrap();
    let state = ReaderState::load(&path).unwrap();
    let (mut journal, _) = crate::journal::StateJournal::open(dir.path()).unwrap();
    journal.save(&state).unwrap();
    drop(journal);
    let mut restarted = reader();
    restarted.state = crate::journal::StateJournal::open(dir.path()).unwrap().1;
    let mut ui = home_ui(dir.path());
    assert_eq!(
        restarted.state.home,
        HomePreferences {
            layout: HomeLayout::Reading,
            cover: false,
            long_title: false,
            shortcuts: [HomeShortcut::Games, HomeShortcut::Books],
        }
    );
    ui.tap(&mut restarted, 160, 696).unwrap();
    assert!(ui.panel == Some(Panel::Books));
    ui.home(&mut restarted).unwrap();
    ui.tap(&mut restarted, 320, 696).unwrap();
    assert!(ui.panel == Some(Panel::HomeMore));
    for label in [
        "Settings",
        "Home",
        "Layout",
        "Classic",
        "Cover",
        "Title",
        "Shortcut 2",
        "Games",
    ] {
        ui.choose(&mut restarted, label).unwrap();
    }
    assert_eq!(restarted.state.home, HomePreferences::default());
    ui.back(&mut restarted).unwrap();
    assert!(ui.panel == Some(Panel::Settings));
}

#[test]
fn home_more_preserves_focus_and_console_commands_with_custom_buttons() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = home_ui(dir.path());
    let mut r = reader();
    r.state.home.layout = HomeLayout::Shelf;
    r.state.home.shortcuts = [HomeShortcut::Authors, HomeShortcut::Folders];
    ui.choose(&mut r, "Games").unwrap();
    assert!(ui.panel == Some(Panel::Games));
    ui.home(&mut r).unwrap();
    ui.tap(&mut r, 479, 799).unwrap();
    assert!(ui.panel == Some(Panel::HomeMore));
    for (label, index) in [("All books", 0), ("Settings", 7), ("Recent books", 8)] {
        ui.choose(&mut r, label).unwrap();
        ui.back(&mut r).unwrap();
        assert!(ui.panel == Some(Panel::HomeMore));
        assert_eq!(ui.selected, index);
    }
    ui.back(&mut r).unwrap();
    assert!(ui.panel == Some(Panel::Root));
    assert_eq!(ui.home_items(&r)[ui.selected].0, "More");
}

#[test]
fn home_lists_recent_unique_books_then_fills_shelf_in_library_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = home_ui(dir.path());
    let mut r = reader();
    let active = r.document.metadata.id.clone();
    let mut library = Library::default();
    for id in [&*active, "a", "b", "c", "b", "d", "e", "f", "g", "h"] {
        library.entries.push(LibraryEntry {
            path: dir.path().join(id),
            metadata: LibraryMetadata {
                id: id.into(),
                title: id.into(),
                author: String::new(),
                language: String::new(),
                tags: Default::default(),
            },
        });
    }
    ui.set_library(library);
    for (id, timestamp) in [("d", 10), ("c", 25), ("b", 40), (&*active, 50)] {
        r.state.set_position(id, Default::default(), timestamp);
    }
    let order = |r: &Reader| {
        ui.home_items(r)
            .into_iter()
            .filter_map(|(_, cmd, _)| match cmd {
                Command::Book(idx) => Some(idx),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    r.state.home.layout = HomeLayout::Reading;
    assert_eq!(order(&r), [2, 3]);
    r.state.home.layout = HomeLayout::Shelf;
    assert_eq!(order(&r), [2, 3, 5, 1, 6, 7]);
    r.record_position(70);
    assert_eq!(
        r.state.books[&active].progress_percent,
        r.book_progress_percent()
    );
    let mut moved = r.position();
    moved.chapter += 1;
    r.state.set_position(&active, moved, 80);
    assert!(r.state.books[&active].progress_percent.is_none());
}

#[test]
fn home_recent_touch_opens_the_selected_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Story.txt"),
        "Once upon a time. ".repeat(90),
    )
    .unwrap();
    let mut ui = home_ui(dir.path());
    let mut r = reader();
    let library = Library::scan(dir.path()).unwrap();
    let id = library.entries[0].metadata.id.clone();
    r.state.set_position(&id, Default::default(), 90);
    ui.set_library(library);
    r.state.home.layout = HomeLayout::Reading;
    ui.tap(&mut r, 120, 512).unwrap();
    assert!(ui.is_opening());
    while ui.is_opening() {
        ui.poll_open(&mut r);
    }
    assert_eq!(r.document.metadata.id, id);
    assert!(!ui.is_open());
}

#[test]
fn home_empty_and_long_multilingual_titles_fit_all_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = reader();
    r.document.metadata.title =
        "Ұзақ атау Қазақстан Невероятноедлинноесловобезпробелов ".repeat(10);
    r.document.metadata.author = "Ә Ө Ұ Ү Қ Ғ Ң І Жақсы".repeat(30);
    let mut library = Library::default();
    library.entries.push(LibraryEntry {
        path: dir.path().join("missing.txt"),
        metadata: LibraryMetadata::from_document(&r.document.metadata),
    });
    for language in Language::ALL {
        for layout in [HomeLayout::Reading, HomeLayout::Shelf, HomeLayout::Classic] {
            let mut ui = home_ui(dir.path());
            ui.set_language(language);
            r.state.home.layout = layout;
            assert!(ui.render(&mut r, 2).unwrap().contains(&0));
            if layout != HomeLayout::Classic {
                ui.tap(&mut r, 190, 200).unwrap();
                assert!(ui.panel == Some(Panel::Books));
                ui.home(&mut r).unwrap();
            }
            ui.set_library(library.clone());
            for cover in [true, false] {
                for long_title in [true, false] {
                    r.state.home.cover = cover;
                    r.state.home.long_title = long_title;
                    let pixels = ui.render(&mut r, if cover { 4 } else { 2 }).unwrap();
                    assert_eq!(pixels.len(), WIDTH * HEIGHT);
                    for row in pixels.as_chunks::<WIDTH>().0.iter().take(76) {
                        assert!(row[202..220].iter().all(|&p| p == 255));
                    }
                    if layout == HomeLayout::Shelf {
                        let rows = pixels.as_chunks::<WIDTH>().0;
                        assert!(rows[259][30..450].iter().all(|&p| p == 0));
                        assert!(rows[264][30..450].iter().all(|&p| p == 255));
                    }
                }
            }
        }
    }
}

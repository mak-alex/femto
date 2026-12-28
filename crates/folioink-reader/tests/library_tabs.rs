use folioink_reader::{
    controller::Reader,
    document::Document,
    layout::{Font, Fonts},
    state::{BookState, Library},
    ui::{Language, ReaderUi},
};

fn library() -> (tempfile::TempDir, ReaderUi, Reader) {
    let dir = tempfile::tempdir().unwrap();
    for (title, author, tags) in [
        (
            "А",
            "ёж",
            r#"<genre>sf_fantasy</genre><genre>adventure</genre><sequence name="Мир"/><sequence name="Зима"/>"#,
        ),
        (
            "Б",
            "Б",
            r#"<genre>adventure</genre><sequence name="Мир"/>"#,
        ),
        (
            "В",
            "Еж",
            r#"<genre>sf_fantasy</genre><sequence name="Зима"/>"#,
        ),
        ("Г", "", ""),
    ] {
        std::fs::write(
            dir.path().join(format!("{title}.fb2")),
            format!(
                "<FictionBook><description><title-info><author><nickname>{author}</nickname></author><book-title>{title}</book-title>{tags}</title-info></description><body><section><p>{title}.</p></section></body></FictionBook>"
            ),
        )
        .unwrap();
    }
    let library = Library::scan(dir.path()).unwrap();
    assert_eq!(library.entries.len(), 4);
    let mut reader = Reader::new(
        Document::from_text("Книга", "Текст для чтения.").unwrap(),
        Fonts::new(
            Font::from_bytes(include_bytes!("../../../tests/fixtures/DejaVuSerif.ttf").to_vec())
                .unwrap(),
        ),
        Default::default(),
    )
    .unwrap();
    for (i, last_opened) in [(1, 7), (2, 15)] {
        reader.state.books.insert(
            library.entries[i].metadata.id.clone(),
            BookState {
                last_opened,
                ..Default::default()
            },
        );
    }
    let mut ui = ReaderUi::default();
    ui.set_language(Language::Russian);
    ui.set_library(library);
    ui.open_library();
    ui.choose(&mut reader, "Все книги").unwrap();
    (dir, ui, reader)
}

fn check(ui: &mut ReaderUi, reader: &mut Reader, title: &str) {
    ui.select(reader).unwrap();
    assert_eq!(ui.opening_path().unwrap().file_stem().unwrap(), title);
    ui.back(reader).unwrap(); // Cancel without changing the book.
}

#[test]
fn toggling_tabs_keeps_title_order_within_author_and_unread_groups() {
    let (_dir, mut ui, mut reader) = library();
    check(&mut ui, &mut reader, "А");
    ui.tap(&mut reader, 240, 75).unwrap();
    check(&mut ui, &mut reader, "Г");
    ui.tap(&mut reader, 405, 75).unwrap();
    check(&mut ui, &mut reader, "Б");
    ui.tap(&mut reader, 405, 75).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "В");
    ui.tap(&mut reader, 70, 75).unwrap();
    check(&mut ui, &mut reader, "В");
    ui.tap(&mut reader, 70, 75).unwrap();
    check(&mut ui, &mut reader, "Б");
    ui.turn(&mut reader, true).unwrap();
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "А");
}

#[test]
fn search_returns_to_the_same_book_and_sort_order() {
    let (_dir, mut ui, mut reader) = library();
    ui.tap(&mut reader, 415, 75).unwrap();
    ui.turn(&mut reader, true).unwrap();
    ui.tap(&mut reader, 360, 25).unwrap();
    assert!(ui.is_editing());
    ui.type_char('ё');
    ui.type_char('ж');
    ui.submit_search();
    check(&mut ui, &mut reader, "А");
    ui.back(&mut reader).unwrap();
    assert!(ui.is_editing());
    ui.back(&mut reader).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "В");
}

#[test]
fn page_buttons_reach_the_tabs_and_search_above_the_first_row() {
    let (_dir, mut ui, mut reader) = library();
    for _ in 0..3 {
        ui.turn(&mut reader, false).unwrap();
    }
    ui.select(&mut reader).unwrap();
    check(&mut ui, &mut reader, "Б");
    for _ in 0..6 {
        ui.turn(&mut reader, false).unwrap();
    }
    ui.select(&mut reader).unwrap();
    assert!(ui.is_editing());
}

#[test]
fn book_cards_share_render_and_hit_boundaries_after_rotation() {
    let (_dir, mut ui, mut reader) = library();
    for (width, height, count, top, row) in [
        (480, 800, 4, 152, 137),
        (800, 480, 2, 132, 134),
        (480, 320, 1, 80, 160),
    ] {
        reader.state.layout.width = width;
        reader.state.layout.height = height;
        ui.tap(&mut reader, 80, 75).unwrap();
        ui.tap(&mut reader, width / 2, 75).unwrap();
        assert_eq!(ui.menu_items(&reader), count);
        for (i, title) in ["А", "Б", "В", "Г"].iter().take(count).enumerate() {
            let y = top + row * i as u32;
            for py in [y, y + row - 1] {
                ui.tap(&mut reader, 200, py).unwrap();
                assert_eq!(ui.opening_path().unwrap().file_stem().unwrap(), *title);
                ui.back(&mut reader).unwrap();
            }
        }
        if count < 4 {
            ui.turn(&mut reader, false).unwrap(); // Focus a header control.
            ui.swipe(&mut reader, true).unwrap();
            check(&mut ui, &mut reader, ["А", "Б", "В", "Г"][count]);
        }
        ui.render(&mut reader, 4).unwrap();
    }
}

#[test]
fn filters_survive_rotation_and_can_be_cleared_from_landscape() {
    let (_dir, mut ui, mut reader) = library();
    ui.tap(&mut reader, 239, 100).unwrap(); // Last pixel of inactive Series.
    ui.choose(&mut reader, "Зима").unwrap();
    reader.state.layout.width = 800;
    reader.state.layout.height = 480;
    ui.tap(&mut reader, 400, 131).unwrap(); // First column of Genre.
    ui.choose(&mut reader, "Приключения (1)").unwrap();
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.tap(&mut reader, 799, 80).unwrap(); // Clear Genre.
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "В");
    ui.tap(&mut reader, 100, 105).unwrap();
    ui.select(&mut reader).unwrap(); // Reconfirm the current series.
    check(&mut ui, &mut reader, "В");
    ui.tap(&mut reader, 399, 131).unwrap(); // Clear Series.
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "Б");
    reader.state.layout.width = 480;
    reader.state.layout.height = 320;
    ui.tap(&mut reader, 240, 75).unwrap();
    ui.turn(&mut reader, false).unwrap();
    ui.select(&mut reader).unwrap(); // Compact layout steps directly to Author.
    check(&mut ui, &mut reader, "Б");
}

#[test]
fn information_icon_opens_details_and_preserves_the_sorted_selection() {
    let (_dir, mut ui, mut reader) = library();
    ui.tap(&mut reader, 80, 75).unwrap();
    ui.tap(&mut reader, 432, 320).unwrap();
    assert!(!ui.is_opening());
    let details = ui.render(&mut reader, 2).unwrap();
    ui.back(&mut reader).unwrap();
    assert!(details != ui.render(&mut reader, 2).unwrap());
    check(&mut ui, &mut reader, "Б");
    ui.tap(&mut reader, 432, 320).unwrap();
    ui.tap(&mut reader, 420, 45).unwrap();
    assert_eq!(ui.opening_path().unwrap().file_stem().unwrap(), "Б");
}

#[test]
fn filters_intersect_all_tags_and_can_be_reset_independently() {
    let (_dir, mut ui, mut reader) = library();
    ui.tap(&mut reader, 60, 126).unwrap();
    ui.tap(&mut reader, 180, 250).unwrap(); // Зима
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "В");
    ui.tap(&mut reader, 330, 126).unwrap();
    assert!(ui.choose(&mut reader, "Без жанра").is_err());
    ui.choose(&mut reader, "Приключения (1)").unwrap();
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.tap(&mut reader, 219, 126).unwrap(); // Clear only the series.
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "Б");
    ui.choose(&mut reader, "Жанр").unwrap();
    ui.choose(&mut reader, "Все жанры").unwrap();
    ui.tap(&mut reader, 240, 75).unwrap();
    check(&mut ui, &mut reader, "Г");
}

#[test]
fn switching_input_preserves_the_selected_book_and_limits_search_to_filtered_titles() {
    let (_dir, mut ui, mut reader) = library();
    ui.turn(&mut reader, false).unwrap();
    ui.turn(&mut reader, false).unwrap();
    ui.select(&mut reader).unwrap(); // Series
    ui.choose(&mut reader, "Мир (2)").unwrap();
    ui.turn(&mut reader, false).unwrap();
    ui.select(&mut reader).unwrap(); // Genre
    ui.choose(&mut reader, "Приключения (2)").unwrap();
    ui.tap(&mut reader, 300, 75).unwrap(); // Author, before Volume
    check(&mut ui, &mut reader, "Б");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.tap(&mut reader, 32, 126).unwrap();
    ui.back(&mut reader).unwrap(); // Cancel a change of series.
    check(&mut ui, &mut reader, "А");
    ui.tap(&mut reader, 360, 25).unwrap();
    assert!(ui.is_editing());
    // Matches two authors in the library, one within the filters.
    ui.type_char('ё');
    ui.type_char('ж');
    ui.submit_search();
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.back(&mut reader).unwrap();
    assert_eq!(ui.query(), "ёж");
    ui.back(&mut reader).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, false).unwrap();
    check(&mut ui, &mut reader, "Б");
    ui.back(&mut reader).unwrap();
    ui.choose(&mut reader, "Поиск").unwrap();
    if ui.query().is_empty() {
        ui.type_char('ё');
        ui.type_char('ж');
    }
    ui.submit_search();
    check(&mut ui, &mut reader, "А");
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "В");
}

#[test]
fn choosing_a_series_shows_the_volume_tab_and_sorts_by_the_chosen_number() {
    let (dir, mut ui, mut reader) = library();
    let mut books = Library::scan(dir.path()).unwrap();
    // The same two books have opposite reading orders in their two series.
    for (entry, (first, second)) in books.entries.iter_mut().zip([("1", "10"), ("2", "2")]) {
        entry.metadata.tags.series = [("Мир", first), ("Цикл", second)]
            .into_iter()
            .map(|(name, n)| folioink_reader::document::Series {
                name: name.into(),
                number: Some(n.into()),
            })
            .collect();
    }
    ui.set_library(books);
    ui.open_library();
    ui.choose(&mut reader, "Все книги").unwrap();
    assert!(ui.choose(&mut reader, "Том").is_err());
    ui.choose(&mut reader, "Серия").unwrap();
    ui.choose(&mut reader, "Цикл").unwrap();
    check(&mut ui, &mut reader, "Б");
    ui.choose(&mut reader, "Жанр").unwrap();
    ui.choose(&mut reader, "Приключения").unwrap();
    check(&mut ui, &mut reader, "Б");
    for (width, height, top) in [(480, 800, 55), (800, 480, 44)] {
        reader.state.layout.width = width;
        reader.state.layout.height = height;
        let pixels = ui.render(&mut reader, 4).unwrap();
        // The active tab's upper border spans its center.
        assert_eq!(pixels[((top + 3) * width + width * 7 / 8) as usize], 0);
        ui.tap(&mut reader, width - 1, top).unwrap(); // Descending.
        check(&mut ui, &mut reader, "А");
        ui.tap(&mut reader, width * 3 / 4 - 1, top).unwrap(); // Author.
        check(&mut ui, &mut reader, "Б");
        ui.tap(&mut reader, width / 4, top).unwrap(); // Title.
        check(&mut ui, &mut reader, "А");
        ui.tap(&mut reader, width * 3 / 4, top).unwrap(); // Volume.
        check(&mut ui, &mut reader, "Б");
    }
    ui.choose(&mut reader, "Серия").unwrap();
    ui.choose(&mut reader, "Мир").unwrap();
    check(&mut ui, &mut reader, "А");
    for _ in 0..3 {
        ui.turn(&mut reader, false).unwrap();
    }
    ui.select(&mut reader).unwrap(); // Volume, after Genre and Series.
    check(&mut ui, &mut reader, "Б");
    ui.tap(&mut reader, 390, 106).unwrap(); // Clear series in landscape.
    assert!(ui.choose(&mut reader, "Том").is_err());
    check(&mut ui, &mut reader, "А");
}

#[test]
fn genre_first_limits_series_counts_and_reset_restores_the_series() {
    let (_dir, mut ui, mut reader) = library();
    ui.choose(&mut reader, "Жанр").unwrap();
    ui.choose(&mut reader, "Без жанра (1)").unwrap();
    check(&mut ui, &mut reader, "Г");
    ui.choose(&mut reader, "Серия").unwrap();
    assert!(ui.choose(&mut reader, "Мир").is_err());
    ui.back(&mut reader).unwrap();
    ui.tap(&mut reader, 460, 126).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.choose(&mut reader, "Жанр").unwrap();
    ui.choose(&mut reader, "Фэнтези (2)").unwrap();
    ui.choose(&mut reader, "Серия").unwrap();
    ui.choose(&mut reader, "Мир (1)").unwrap();
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "А");
    ui.tap(&mut reader, 460, 126).unwrap();
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "Б");
    ui.choose(&mut reader, "Серия").unwrap();
    ui.choose(&mut reader, "Все серии").unwrap();
    ui.tap(&mut reader, 240, 75).unwrap();
    check(&mut ui, &mut reader, "Г");
}

#[test]
fn author_heading_repeats_only_on_a_new_page_or_for_a_new_author() {
    let (dir, mut ui, mut reader) = library();
    for name in ["Д", "Е"] {
        std::fs::write(dir.path().join(format!("{name}.txt")), name).unwrap();
    }
    let mut books = Library::scan(dir.path()).unwrap();
    for (index, entry) in books.entries.iter_mut().enumerate() {
        entry.metadata.author = if index < 5 {
            "Александр Пушкин"
        } else {
            "Иван Тургенев"
        }
        .into();
    }
    ui.set_library(books);
    ui.open_library();
    ui.choose(&mut reader, "Все книги").unwrap();
    ui.tap(&mut reader, 400, 75).unwrap();
    check(&mut ui, &mut reader, "А");

    // To the right of the single-letter titles, ink at the top of a row
    // can only belong to the author heading.
    let heading = |pixels: &[u8], row: usize| {
        let y = 159 + row * 137;
        (y..y + 28).any(|line| pixels[line * 480 + 120..line * 480 + 350].contains(&0))
    };
    let first = ui.render(&mut reader, 2).unwrap();
    assert!(heading(&first, 0));
    assert!((1..4).all(|i| !heading(&first, i)));
    ui.swipe(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "Д");
    let second = ui.render(&mut reader, 2).unwrap();
    assert!(heading(&second, 0));
    assert!(heading(&second, 1));
    ui.turn(&mut reader, true).unwrap();
    check(&mut ui, &mut reader, "Е");
    ui.swipe(&mut reader, false).unwrap();
    check(&mut ui, &mut reader, "А");
}

use super::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Card(PathBuf);
impl Card {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "fix4-ui-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("books")).unwrap();
        Self(root)
    }
    fn put(&self, title: &str, text: impl AsRef<[u8]>) {
        fs::write(self.0.join("books").join(title), text).unwrap();
    }
    fn init(&self) -> (Reader, Frame) {
        let mut app = Reader::new();
        app.set_root(self.0.to_str().unwrap());
        let mut frame = [0; FRAME_SIZE];
        app.init(&mut frame, true);
        (app, frame)
    }
}
impl Drop for Card {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn keys(r: &mut Reader, f: &mut Frame, buttons: &[u8]) {
    for &key in buttons {
        r.key(f, key);
    }
}

fn novel() -> String {
    (1..=1200)
        .map(|i| format!("Глава {i}. Қар жауды. Ертең таңертең жолға шығамыз.\r\n"))
        .collect()
}

#[test]
fn focus_and_render_survive_all_exit_keys_with_long_titles() {
    let card = Card::new();
    for i in 0..11 {
        let title = format!(
            "{i:02} {} {}.txt",
            "Әліпби".repeat(5),
            "Бесконечность".repeat(3)
        );
        card.put(&title, "Сәлем!\nУтро в горах.");
    }
    let (mut r, mut f) = card.init();
    assert_eq!(r.count(), 11);
    // Power > Home > Shelf > Classic.
    keys(&mut r, &mut f, &[7, 2, 2, 5, 5, 6, 4, 2, 2]);
    assert_eq!(r.selected, 9);
    let shelf = f;
    let middle = (127 + 2 * 86 + 42) * 60;
    assert_eq!(f[middle + 1] & 0x0f, 0); // left rail
    assert_eq!(f[middle + 2] & 0xc0, 0);
    assert_eq!(f[middle + 3], 0xff); // white under all text
    assert_eq!(f[middle + 58] & 0x30, 0); // thin right border
    for route in [
        &[6, 2, 6][..],
        &[7, 7],
        &[5, 6],
        &[5, 5, 2, 6, 6],
        &[5, 7, 4, 4, 4, 4, 5],
    ] {
        keys(&mut r, &mut f, route);
        assert_eq!(r.screen, Screen::Home);
        assert_eq!(r.selected, 9);
        assert_eq!(f, shelf);
    }
    keys(&mut r, &mut f, &[3, 1]);
    assert_eq!(r.selected, 1);
    let capture = f;
    keys(&mut r, &mut f, &[0, 8, 255]);
    assert_eq!(f, capture);
    keys(&mut r, &mut f, &[4, 4, 4]);
    assert_eq!(r.selected, 8);
    keys(&mut r, &mut f, &[3, 3]);
    assert_eq!(r.selected, 1);
}

#[test]
fn reading_bookmark_and_preferences_resume_after_restart() {
    let card = Card::new();
    card.put("Қыс.txt", novel());
    let (mut r, mut f) = card.init();
    keys(&mut r, &mut f, &[5, 2, 4]);
    let saved = r.page.start;
    assert!(saved > 0);
    keys(&mut r, &mut f, &[5, 2, 2, 5]);
    assert_eq!(r.books.bookmark(), Some(saved));
    keys(&mut r, &mut f, &[2, 7, 5, 2, 5, 5, 7]);
    assert_eq!((r.language, r.size, r.screen), (2, 2, Screen::Reading));
    assert!(r.page.start > saved);
    let pos = r.page.start;
    let previous_frame = f;
    drop(r);
    let (mut r, mut f) = card.init();
    assert_eq!((r.language, r.size), (2, 2));
    r.key(&mut f, 5);
    assert_eq!(r.page.start, pos);
    assert_eq!(r.books.bookmark(), Some(saved));
    assert_eq!(previous_frame, f);
    keys(&mut r, &mut f, &[7, 4, 4, 4, 5]);
    assert_eq!(r.page.start, saved);
    keys(&mut r, &mut f, &[5, 2, 2, 5]);
    assert_eq!(r.books.bookmark(), None);
    keys(&mut r, &mut f, &[5, 2, 2, 2, 5]);
    assert_eq!(r.page.start, 0);
    keys(&mut r, &mut f, &[6, 5]);
    assert_eq!(r.books.bookmark(), None);
    assert_eq!(r.page.start, 0);
}

#[test]
fn backward_after_resume_and_tail_utf8_are_exact() {
    let card = Card::new();
    let text = novel();
    card.put("Алматы.txt", &text);
    let (mut r, mut f) = card.init();
    r.key(&mut f, 5);
    let mut last = 0;
    for _ in 0..71 {
        r.key(&mut f, 2);
        assert!(r.page.start > last);
        last = r.page.start;
        assert!(text.is_char_boundary(last as usize));
    }
    let expected = f;
    keys(&mut r, &mut f, &[1, 2]);
    assert_eq!(f, expected);
    keys(&mut r, &mut f, &[6, 5, 3, 1]);
    assert!(r.page.start < last);
    keys(&mut r, &mut f, &[2, 4]);
    assert_eq!(r.page.start, last);
    assert_eq!(f, expected);
    while r.page.next < r.books.size() {
        let before = r.page.start;
        r.key(&mut f, 4);
        assert!(r.page.start > before);
    }
    let final_frame = f;
    keys(&mut r, &mut f, &[4, 2, 3, 4]);
    assert_eq!(f, final_frame);
}

#[test]
fn errors_card_absence_rescan_and_invalid_settings() {
    let card = Card::new();
    let (mut r, mut f) = card.init();
    let empty = f;
    r.init(&mut f, false);
    assert_eq!(r.count(), 0);
    assert_ne!(f, empty);
    keys(&mut r, &mut f, &[7, 5, 6]);
    assert!(r.settings_failed);
    r.init(&mut f, true);
    assert_eq!(empty, f);
    card.put("00.txt", [0xff, 0xf0]);
    card.put("01.txt", "Лист");
    keys(&mut r, &mut f, &[4, 4, 5]);
    assert_eq!(r.count(), 2);
    r.key(&mut f, 5);
    assert_eq!(r.screen, Screen::Invalid);
    keys(&mut r, &mut f, &[6, 2, 5, 2, 5]);
    assert_eq!(r.screen, Screen::Reading);
    keys(&mut r, &mut f, &[6, 6, 6, 2, 2, 2, 5]);
    assert_eq!(r.selected, 1);
    fs::write(card.0.join("settings.bin"), b"FIX1\xff\xff\x00\x00").unwrap();
    r.init(&mut f, true);
    assert_eq!((r.language, r.size), (0, 1));
}

#[test]
fn bounded_memory_and_page_geometry() {
    assert!(core::mem::size_of::<Reader>() < 16 * 1024);
    assert_eq!(FRAME_SIZE, 48_000);
    let mut f = [0; FRAME_SIZE];
    let mut d = graphics::Canvas(&mut f);
    d.clear();
    d.rect(0, 0, 1, 1, false);
    assert_eq!(d.0[0], 0x7f);
    d.rect(479, 799, 10, 7, false);
    assert_eq!(d.0[FRAME_SIZE - 1], 0xfe);
}

#[test]
fn suspend_releases_the_volume_and_wakes_with_saved_progress() {
    let card = Card::new();
    card.put("Morning.txt", novel());
    let (mut r, mut f) = card.init();
    keys(&mut r, &mut f, &[5, 4, 5, 4, 4, 5]);
    let position = r.page.start;
    assert!(position > 0);
    assert_eq!(r.books.bookmark(), Some(position));
    r.suspend();
    assert_eq!(r.count(), 0);
    assert_eq!(r.books.read(0, &mut [0; 16]), 0);
    r.init(&mut f, true);
    r.key(&mut f, 5);
    assert_eq!(r.screen, Screen::Reading);
    assert_eq!(r.page.start, position);
    assert_eq!(r.books.bookmark(), Some(position));
}

#[test]
fn all_menu_focus_rows_have_white_interiors() {
    let card = Card::new();
    card.put("Әңгімелер.txt", novel());
    let (mut r, mut f) = card.init();
    keys(&mut r, &mut f, &[5, 5, 2, 2, 5, 7]);
    for row in 0..BOOK_MENU.len() {
        let base = (126 + row * 64 + 12) * 60;
        assert!(f[base + 4..base + 55].iter().all(|p| *p == 0xff));
        assert_eq!(f[base + 1] & 0x0f, 0);
        r.key(&mut f, 4);
    }
    assert_eq!(r.option, BOOK_MENU.len() - 1);
}

#[test]
fn home_library_and_sections_restore_focus_in_each_theme() {
    let card = Card::new();
    for i in 0..16 {
        card.put(&format!("Author — Book {i:02}.txt"), novel());
    }
    let (mut r, mut f) = card.init();
    assert_eq!(r.theme, Theme::Reading);
    keys(&mut r, &mut f, &[1, 3, 4]);
    assert_eq!(r.home_row, 0);
    keys(&mut r, &mut f, &[2, 2, 2]);
    assert_eq!(r.home_row, 1);
    let home = f;
    keys(&mut r, &mut f, &[6, 5]);
    assert_eq!(r.screen, Screen::Game);
    keys(&mut r, &mut f, &[6, 6]);
    assert_eq!(f, home);
    r.key(&mut f, 5);
    assert_eq!(r.screen, Screen::Shelf);
    keys(&mut r, &mut f, &[2, 2, 2, 2, 2, 4, 4]);
    assert_eq!(r.selected, 15);
    keys(&mut r, &mut f, &[4, 3]);
    assert_eq!(r.selected, 12);
    keys(&mut r, &mut f, &[3, 3]);
    assert_eq!(r.selected, 5);
    keys(&mut r, &mut f, &[5, 2, 6, 2, 5, 2, 6, 2, 5, 2, 6, 6]);
    assert_eq!(r.home_row, 3);
    assert_eq!(r.current(), 7);
    assert_eq!(r.find(r.recent[1].id), Some(6));
    assert_eq!(r.find(r.recent[2].id), Some(5));
    for theme in [Theme::Shelf, Theme::Classic, Theme::Reading] {
        keys(&mut r, &mut f, &[7, 2, 2, 5, 6, 2]);
        assert_eq!(r.theme, theme);
        let before = f;
        keys(&mut r, &mut f, &[6, 2, 6]);
        assert_eq!(r.screen, Screen::Home);
        assert_eq!(f, before);
    }
    let (mut r, mut f) = card.init();
    assert_eq!(r.current(), 7);
    assert_eq!(r.home_books(), 3);
    r.key(&mut f, 5);
    assert!(r.page.start > 0);
    keys(&mut r, &mut f, &[6, 2, 5]);
    assert_eq!(r.selected, 6);
    assert!(r.page.start > 0);
}

#[test]
fn remapping_is_bijective_and_priority_and_preferences_survive_reboot() {
    let card = Card::new();
    card.put("Тұман.txt", novel());
    let (mut r, mut f) = card.init();
    for mask in 0..16 {
        r.bindings = mask;
        let mut keys = [1, 2, 3, 4, 5, 6, 7].map(|k| r.mapped(k));
        assert_eq!(keys[6], 7);
        keys.sort();
        assert_eq!(keys, [1, 2, 3, 4, 5, 6, 7]);
    }
    r.bindings = 0;
    keys(&mut r, &mut f, &[7, 2, 2, 5, 2, 5, 2, 5, 2, 2, 5, 1, 5]);
    assert_eq!(r.screen, Screen::Controls);
    keys(&mut r, &mut f, &[5, 4, 5, 4, 5, 3, 5, 5, 5]);
    assert_eq!(r.bindings, 15);
    drop(r);
    let (mut r, mut f) = card.init();
    assert_eq!(
        (r.theme, r.cover, r.long_titles, r.bindings, r.priority),
        (Theme::Shelf, true, false, 15, 1)
    );
    assert_eq!(r.mapped(1), 4);
    assert_eq!(r.mapped(3), 2);
    keys(&mut r, &mut f, &[5, 6]);
    assert_eq!(r.screen, Screen::Shelf);
    keys(&mut r, &mut f, &[5, 3, 6]);
    assert_eq!(r.screen, Screen::Game);
    keys(&mut r, &mut f, &[5, 5, 7, 3, 3, 3, 3, 3, 6, 7]);
    assert_eq!(r.screen, Screen::ShelfMenu);
    assert_eq!(r.bindings, 0);
    drop(r);
    assert_eq!(card.init().0.bindings, 0);
}

#[test]
fn truncated_settings_and_removed_books_never_select_an_invalid_file() {
    let card = Card::new();
    card.put("A.txt", novel());
    card.put("B.txt", novel());
    let (mut r, mut f) = card.init();
    keys(&mut r, &mut f, &[5, 6, 2, 5, 2, 5, 6]);
    assert_eq!(r.current(), 1);
    fs::remove_file(card.0.join("books/B.txt")).unwrap();
    r.init(&mut f, true);
    assert_eq!(r.current(), 0);
    assert_eq!(r.home_books(), 1);
    let file = card.0.join("settings.bin");
    let bytes = fs::read(&file).unwrap();
    for len in [0, 8, 47, 55] {
        fs::write(&file, &bytes[..len]).unwrap();
        r.init(&mut f, true);
        assert_eq!(r.recent[0].id, 0);
        assert_eq!(r.bindings, 0);
    }
}

#[test]
fn sidecar_cache_is_optional_and_reloaded_on_refresh() {
    let card = Card::new();
    card.put("Кітап.txt", novel());
    let mut pbm = b"P4\n64 96\n".to_vec();
    pbm.extend([0x80; 768]);
    card.put("Кітап.pbm", pbm);
    let (mut r, mut f) = card.init();
    assert!(r.cover_id.is_none());
    keys(&mut r, &mut f, &[7, 2, 2, 2, 5, 6]);
    assert!(r.cover_present);
    assert_eq!(f[119 * 60 + 4] & 0x60, 0);
    fs::remove_file(card.0.join("books/Кітап.pbm")).unwrap();
    keys(&mut r, &mut f, &[5, 4, 6]);
    assert!(r.cover_present);
    keys(&mut r, &mut f, &[6, 2, 2, 2, 5]);
    assert!(!r.cover_present);
}

#[test]
fn game_accessible_from_empty_card_and_without_card() {
    let card = Card::new();
    let (mut r, mut f) = card.init();
    for mounted in [true, false] {
        r.init(&mut f, mounted);
        keys(&mut r, &mut f, &[6, 5]);
        assert_eq!(r.screen, Screen::Game);
        let cover = f;
        r.key(&mut f, 5);
        assert_ne!(f, cover);
        assert_eq!(r.settings_failed, !mounted);
        keys(&mut r, &mut f, &[6, 6, 6]);
        assert_eq!(r.screen, Screen::Home);
    }
}

#[test]
fn display_preferences_survive_restart_and_cleanup_is_one_shot() {
    let card = Card::new();
    card.put("Кітап.txt", novel());
    let (mut r, mut f) = card.init();
    assert_eq!(
        (r.refresh_interval(), r.indicator),
        (10, Indicator::Voltage)
    );
    // A card written before the new options had zero in the reserved bytes.
    r.settings();
    assert_eq!(
        &fs::read(card.0.join("settings.bin")).unwrap()[45..48],
        &[0; 3]
    );
    r.init(&mut f, true);
    keys(&mut r, &mut f, &[7, 2, 2, 2, 2, 2, 2, 2, 5]);
    assert_eq!(r.screen, Screen::Display);
    for interval in [15, 1, 5, 10, 15] {
        r.key(&mut f, 5);
        assert_eq!(r.refresh_interval(), interval);
    }
    r.key(&mut f, 2);
    for indicator in [
        Indicator::Language,
        Indicator::Hidden,
        Indicator::Voltage,
        Indicator::Language,
    ] {
        r.key(&mut f, 5);
        assert_eq!(r.indicator, indicator);
    }
    r.key(&mut f, 2);
    let unchanged = f;
    r.key(&mut f, 5);
    assert_eq!(r.refresh_interval(), 0);
    assert_eq!(r.refresh_interval(), 15);
    assert_eq!(f, unchanged);
    r.key(&mut f, 6);
    assert_eq!((r.screen, r.option), (Screen::ShelfMenu, 7));
    r.init(&mut f, true);
    assert_eq!(
        (r.refresh_interval(), r.indicator),
        (15, Indicator::Language)
    );
    // The book action returns to the exact same text, even with a bookmark.
    keys(&mut r, &mut f, &[5, 2]);
    for bookmarked in [false, true] {
        if bookmarked {
            keys(&mut r, &mut f, &[5, 2, 2, 5]);
        }
        let page = f;
        let start = r.page.start;
        keys(&mut r, &mut f, &[7, 4, 4, 4, 4, 4, 4, 4, 5]);
        assert_eq!((r.screen, r.page.start), (Screen::Reading, start));
        assert_eq!(f, page);
        assert_eq!(r.refresh_interval(), 0);
        assert_eq!(r.refresh_interval(), 15);
    }
}

#[test]
fn battery_noise_and_hidden_indicator_do_not_change_the_frame() {
    let card = Card::new();
    let (mut r, mut f) = card.init();
    let language = f;
    r.update_battery(4050);
    r.render(&mut f);
    let voltage = f;
    assert_ne!(language, voltage);
    for mv in [4011, 4040, 4060, 4089] {
        r.update_battery(mv);
        r.render(&mut f);
        assert_eq!(voltage, f);
    }
    r.update_battery(4010);
    r.render(&mut f);
    assert_ne!(voltage, f);
    r.indicator = Indicator::Language;
    r.render(&mut f);
    assert_eq!(language, f);
    r.indicator = Indicator::Hidden;
    r.render(&mut f);
    let hidden = f;
    assert_ne!(hidden, language);
    r.update_battery(0);
    r.render(&mut f);
    assert_eq!(hidden, f);
    r.indicator = Indicator::Voltage;
    r.render(&mut f);
    assert_eq!(f, language);
}

#[test]
fn nested_books_show_basenames_and_the_empty_shelf_counts_unsupported_files() {
    let card = Card::new();
    let folder = card.0.join("Long folder — not the author");
    fs::create_dir(&folder).unwrap();
    let (mut r, mut frame) = card.init();
    let empty = frame;
    fs::write(folder.join("Book.epub"), b"").unwrap();
    keys(&mut r, &mut frame, &[2, 2, 5]);
    assert_eq!(r.books.unsupported(), 1);
    assert_ne!(empty, frame);
    let one = frame;
    fs::write(card.0.join("Book.fb2.zip"), b"").unwrap();
    r.key(&mut frame, 5);
    assert_eq!(r.books.unsupported(), 2);
    assert_ne!(&one[90 * 60..132 * 60], &frame[90 * 60..132 * 60]);
    fs::write(folder.join("Я.txt"), "Текст").unwrap();
    r.key(&mut frame, 5);
    assert_eq!(r.books.title(0), "Я");
    assert_eq!(r.count(), 1);
    let other = Card::new();
    other.put("Я.txt", "Текст");
    let (mut plain, mut other_frame) = other.init();
    for theme in [Theme::Reading, Theme::Shelf, Theme::Classic] {
        r.theme = theme;
        plain.theme = theme;
        r.render(&mut frame);
        plain.render(&mut other_frame);
        assert_eq!(frame, other_frame);
    }
}

#[test]
fn partial_scan_changes_the_list_label_in_all_layouts() {
    let card = Card::new();
    card.put("A.txt", "Text");
    let (mut r, mut frame) = card.init();
    // A directory beyond the scan limit, with the same one visible book.
    let deep = card.0.join("a/b/c/d/e/f/g/h/i");
    for theme in [Theme::Reading, Theme::Shelf, Theme::Classic] {
        r.theme = theme;
        r.render(&mut frame);
        let full = frame;
        fs::create_dir_all(&deep).unwrap();
        r.scan();
        assert!(r.books.truncated());
        assert_eq!(r.count(), 1);
        r.render(&mut frame);
        assert_ne!(full, frame);
        fs::remove_dir(&deep).unwrap();
        r.scan();
        assert!(!r.books.truncated());
    }
}

#[test]
fn empty_card_actions_follow_every_remapping_and_restore_the_selected_row() {
    let card = Card::new();
    for i in 0..6 {
        fs::write(card.0.join(format!("{i}.epub")), b"").unwrap();
    }
    let (mut r, mut frame) = card.init();
    assert_eq!((r.count(), r.books.epub_count()), (0, 6));
    for mounted in [true, false] {
        for language in 0..LANGUAGE.len() {
            for bindings in 0..16 {
                r.init(&mut frame, mounted);
                r.bindings = bindings;
                r.language = language;
                r.render(&mut frame);
                let key = |logical| (1..=6).find(|&k| r.mapped(k) == logical).unwrap();
                let (left, right, up, down, ok, back) =
                    (key(1), key(2), key(3), key(4), key(5), key(6));

                let first = frame;
                keys(&mut r, &mut frame, &[left, up, ok]);
                assert_eq!(r.screen, Screen::Game);
                r.key(&mut frame, back);
                assert_eq!((r.screen, r.empty_row), (Screen::Home, 0));
                assert_eq!(first, frame);
                r.key(&mut frame, right);
                let settings = frame;
                assert_ne!(first, settings);
                r.key(&mut frame, ok);
                assert_eq!(r.screen, Screen::ShelfMenu);
                r.key(&mut frame, back);
                assert_eq!(frame, settings);
                keys(&mut r, &mut frame, &[down, down, right, ok]);
                assert_eq!((r.empty_row, r.language), (3, (language + 1) % 3));
                keys(&mut r, &mut frame, &[up, ok]);
                assert_eq!((r.empty_row, r.checked_card), (2, true));
                keys(&mut r, &mut frame, &[7, back]);
                assert_eq!((r.screen, r.empty_row), (Screen::Home, 2));
                keys(&mut r, &mut frame, &[back, right, ok]);
                assert_eq!(r.screen, Screen::Shelf);
                keys(&mut r, &mut frame, &[left, up, ok]);
                assert_eq!(r.screen, Screen::Game);
                r.key(&mut frame, 7);
                assert_eq!((r.screen, r.empty_row), (Screen::Shelf, 0));
                r.key(&mut frame, back);
                assert_eq!((r.screen, r.option), (Screen::Sections, 1));
                r.key(&mut frame, back);
                assert_eq!(r.screen, Screen::Home);
            }
        }
    }
}

#[test]
fn empty_library_focus_and_hints_match_the_physical_buttons() {
    let card = Card::new();
    let (mut r, mut frame) = card.init();
    for language in 0..LANGUAGE.len() {
        r.language = language;
        r.bindings = 0;
        r.empty_row = 0;
        for row in 0..EMPTY_ACTIONS.len() {
            r.render(&mut frame);
            let base = (278 + row * 87 + 13) * 60;
            assert_eq!(frame[base + 1] & 0x0f, 0);
            assert!(frame[base + 4..base + 55].iter().all(|p| *p == 0xff));
            r.key(&mut frame, 4);
        }
        let normal = frame;
        r.bindings = 2 | 4 | 8;
        r.render(&mut frame);
        assert_eq!(&frame[..689 * 60], &normal[..689 * 60]);
        assert_eq!(&frame[710 * 60..750 * 60], &normal[710 * 60..750 * 60]);
        assert_ne!(&frame[758 * 60..787 * 60], &normal[758 * 60..787 * 60]);
    }
}

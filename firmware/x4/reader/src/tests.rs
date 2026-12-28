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
fn queued_moves_preserve_focus_and_the_final_frame() {
    let card = Card::new();
    for i in 0..11 {
        card.put(&format!("{i:02}.txt"), "Book");
    }
    let (mut r, mut frame) = card.init();
    for screen in [Screen::Reading, Screen::Game, Screen::Invalid] {
        r.screen = screen;
        assert!(!r.can_coalesce());
        assert!(!r.can_burst());
    }
    r.screen = Screen::Shelf;
    r.settings_failed = true;
    assert!(!r.can_coalesce());
    r.settings_failed = false;
    r.progress_failed = true;
    assert!(!r.can_coalesce());
    r.progress_failed = false;
    r.clear_pending = true;
    assert!(!r.can_coalesce());
    assert!(!r.can_burst());
    r.clear_pending = false;
    r.checked_card = true;
    assert!(!r.can_coalesce());
    r.checked_card = false;

    let (mut single, mut expected) = card.init();
    for screen in [
        Screen::Home,
        Screen::Shelf,
        Screen::Sections,
        Screen::ShelfMenu,
        Screen::Controls,
        Screen::Display,
        Screen::BookMenu,
    ] {
        single.show(screen, 0);
        r.show(screen, 0);
        for bindings in [0, 1, 15] {
            single.bindings = bindings;
            r.bindings = bindings;
            // Include opposite directions at the list boundary, page to
            // row transitions, and repeated single-row moves.
            for [first, second] in [[1, 2], [2, 2], [4, 2], [3, 1]] {
                assert!(r.can_coalesce());
                assert_eq!(r.can_burst(), screen != Screen::Home);
                r.apply_key(first);
                assert_eq!(r.screen, screen);
                r.key(&mut frame, second);
                keys(&mut single, &mut expected, &[first, second]);
                assert_eq!(r.option, single.option);
                assert_eq!(r.selected, single.selected);
                assert_eq!(r.preferred, single.preferred);
                assert_eq!(r.home_row, single.home_row);
                assert!(frame == expected);
            }
        }
    }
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
    // Settings shortcut > Home > Shelf > Classic.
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
    keys(&mut r, &mut f, &[5]);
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
    assert!(core::mem::size_of::<Reader>() < 22 * 1024);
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
fn shutdown_releases_the_volume_and_preserves_saved_progress() {
    let card = Card::new();
    card.put("Morning.txt", novel());
    let (mut r, mut f) = card.init();
    keys(&mut r, &mut f, &[5, 4, 5, 4, 4, 5]);
    let position = r.page.start;
    assert!(position > 0);
    assert_eq!(r.books.bookmark(), Some(position));
    r.standby(&mut f, true);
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
fn sleep_restores_the_exact_page_menu_and_game_without_an_input() {
    let card = Card::new();
    card.put("Morning.txt", novel());
    let (mut r, mut f) = card.init();
    for (route, expected) in [
        (&[][..], Screen::Home),
        (&[5, 4, 4], Screen::Reading),
        (&[5, 2, 2], Screen::BookMenu),
        (&[5, 4], Screen::Reading),
        (&[6, 6], Screen::Sections),
        (&[5, 5, 2], Screen::Game),
    ] {
        keys(&mut r, &mut f, route);
        assert_eq!(r.screen, expected);
        let current = f;
        let before = (r.page.start, r.option, r.game.encode());
        r.standby(&mut f, false);
        assert!(r.mounted && r.scanned && !r.clear_pending);
        assert_eq!(r.screen, expected);
        assert!(current != f);
        if expected == Screen::Reading {
            // Even a full page of text is left completely untouched.
            assert_eq!(&f[..732 * 60], &current[..732 * 60]);
        }
        r.resume(&mut f);
        assert_eq!(before, (r.page.start, r.option, r.game.encode()));
        assert!(current == f);
    }
    let state = r.game.encode();
    r.standby(&mut f, true);
    r.suspend();
    r.init(&mut f, true);
    assert_eq!(r.screen, Screen::Home);
    assert_eq!(r.game.encode(), state);
}

#[test]
fn power_status_is_localized_and_only_warns_after_failed_saves() {
    let mut r = Reader::new();
    let mut frame = [0; FRAME_SIZE];
    let mut last = None;
    for language in 0..3 {
        r.init(&mut frame, false);
        r.language = language;
        r.standby(&mut frame, false);
        let sleeping = frame;
        r.resume(&mut frame);
        r.standby(&mut frame, true);
        assert!(sleeping != frame);
        if let Some((previous_sleep, previous_off)) = &last {
            assert!(previous_sleep != &sleeping);
            assert!(previous_off != &frame);
        }
        last = Some((sleeping, frame));
        assert!(frame[700 * 60..].iter().all(|&b| b == 0xff));
        r.game_failed = true;
        r.standby(&mut frame, true);
        assert!(frame[730 * 60..].iter().any(|&b| b != 0xff));
    }
}

#[test]
fn standby_retries_bookmarks_and_game_when_storage_recovers() {
    let card = Card::new();
    card.put("Morning.txt", novel());
    let (mut r, mut f) = card.init();
    let progress = card.0.join("progress");
    let temp = card.0.join("temp");
    keys(&mut r, &mut f, &[5, 4]);
    let position = r.page.start;
    fs::rename(&progress, &temp).unwrap();
    keys(&mut r, &mut f, &[5, 4, 4, 5]);
    assert!(r.progress_failed);
    fs::rename(&temp, &progress).unwrap();
    r.standby(&mut f, false);
    r.resume(&mut f);
    assert_eq!(r.books.bookmark(), Some(position));
    assert!(!r.progress_failed);

    keys(&mut r, &mut f, &[6, 6, 5]);
    fs::rename(&progress, &temp).unwrap();
    r.key(&mut f, 5);
    assert!(r.game_failed);
    fs::rename(&temp, &progress).unwrap();
    r.standby(&mut f, true);
    assert!(!r.game_failed);
    assert_eq!(r.books.load_game(), Some(r.game.encode()));
}

#[test]
fn unchanged_settings_are_not_rewritten_on_repeated_sleep_or_shutdown() {
    let card = Card::new();
    card.put("Morning.txt", novel());
    let (mut r, mut f) = card.init();
    keys(&mut r, &mut f, &[5, 4, 4]);
    r.standby(&mut f, false);
    let settings = card.0.join("settings.bin");
    let file = fs::File::open(&settings).unwrap();
    let stamp = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(3600);
    file.set_modified(stamp).unwrap();
    r.resume(&mut f);
    r.standby(&mut f, false);
    r.resume(&mut f);
    r.standby(&mut f, true);
    r.suspend();
    assert_eq!(fs::metadata(settings).unwrap().modified().unwrap(), stamp);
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
    assert_eq!(r.bindings, 15);
    // The virtual shortcut never resets keys. Select the last row in Buttons.
    keys(&mut r, &mut f, &[6, 3, 3, 3, 3, 6]);
    assert_eq!(r.screen, Screen::Controls);
    assert_eq!(r.bindings, 0);
    drop(r);
    assert_eq!(card.init().0.bindings, 0);
}

#[test]
fn every_layout_can_reach_reset_through_sections_without_debug_keys() {
    let card = Card::new();
    card.put("Morning.txt", novel());
    for mask in 0..16 {
        let (mut r, mut f) = card.init();
        r.bindings = mask;
        r.settings();
        let key = |logical| (1..=6).find(|&k| r.mapped(k) == logical).unwrap();
        let (back, next, ok) = (key(6), key(2), key(5));
        keys(&mut r, &mut f, &[back, next, next, ok]);
        assert_eq!(r.screen, Screen::ShelfMenu);
        keys(&mut r, &mut f, &[next, next, next, next, next, ok]);
        assert_eq!(r.screen, Screen::Controls);
        keys(&mut r, &mut f, &[next, next, next, next, ok]);
        assert_eq!(r.bindings, 0);
        assert_eq!(card.init().0.bindings, 0);
    }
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
        assert_eq!(r.game_failed, !mounted);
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
    for interval in [15, 1, 5, AUTO_REFRESH, 10, 15] {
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
fn auto_refresh_is_appended_to_saved_indices_and_manual_clean_still_works() {
    let card = Card::new();
    let (mut r, mut f) = card.init();
    for (slot, expected) in [10, 15, 1, 5, 255].into_iter().enumerate() {
        r.interval = slot;
        r.settings();
        assert_eq!(
            fs::read(card.0.join("settings.bin")).unwrap()[45] as usize,
            slot
        );
        r.init(&mut f, true);
        assert_eq!(r.refresh_interval(), expected);
    }
    for lang in 0..LANGUAGE.len() {
        r.language = lang;
        r.show(Screen::Display, 0);
        r.render(&mut f);
        let auto = f;
        keys(&mut r, &mut f, &[2, 2, 5]);
        assert_eq!(r.refresh_interval(), 0);
        assert_eq!(r.refresh_interval(), 255);
        keys(&mut r, &mut f, &[1, 1, 5]);
        assert_eq!(r.refresh_interval(), 10);
        let auto_hint = (470 * WIDTH / 8)..(500 * WIDTH / 8);
        assert!(auto[auto_hint.clone()] != f[auto_hint]);
        keys(&mut r, &mut f, &[5, 5, 5, 5]);
        assert_eq!(r.refresh_interval(), 255);
    }
}

#[test]
fn fast_mode_is_opt_in_independent_of_interval_and_saved_in_fix2() {
    let card = Card::new();
    let path = card.0.join("settings.bin");
    let (mut r, mut f) = card.init();
    assert!(!r.fast_mode);
    for (slot, interval) in REFRESH_INTERVALS.into_iter().enumerate() {
        r.interval = slot;
        r.indicator = Indicator::Language;
        r.settings();
        let normal = fs::read(&path).unwrap();
        assert_eq!(normal.len(), 56);
        assert_eq!(normal[47], 0);

        // Interval, indicator and the one-shot clean stay in their old slots.
        keys(&mut r, &mut f, &[7, 2, 2, 2, 2, 2, 2, 2, 5, 2, 2, 2, 5]);
        assert_eq!((r.screen, r.option), (Screen::Display, 3));
        assert!(r.fast_mode);
        let fast = fs::read(&path).unwrap();
        assert_eq!(&fast[..47], &normal[..47]);
        assert_eq!(fast[47], 1);

        r.init(&mut f, true);
        assert!(r.fast_mode);
        assert_eq!(r.refresh_interval(), interval);
        assert_eq!(r.indicator, Indicator::Language);
        r.show(Screen::Display, 2);
        r.key(&mut f, 5);
        assert_eq!(r.refresh_interval(), 0);
        assert_eq!(r.refresh_interval(), interval);
        assert!(r.fast_mode);
        keys(&mut r, &mut f, &[2, 5]);
        assert!(!r.fast_mode);
        assert_eq!(fs::read(&path).unwrap(), normal);

        r.fast_mode = true;
        r.init(&mut f, true);
        assert!(!r.fast_mode);
        assert_eq!(r.refresh_interval(), interval);
    }

    // An old card or a missing card must clear any previous fast selection.
    fs::write(path, [b'F', b'I', b'X', b'1', 2, 1, !2u8, !1u8]).unwrap();
    r.fast_mode = true;
    r.init(&mut f, true);
    assert_eq!((r.size, r.language, r.fast_mode), (2, 1, false));
    r.fast_mode = true;
    r.init(&mut f, false);
    assert!(!r.fast_mode);
    // With no card, the speed still takes effect for this session. The menu
    // hint and ghosting advice must fit above the separate persistence error.
    for language in 0..LANGUAGE.len() {
        r.language = language;
        r.fast_mode = false;
        r.show(Screen::Display, 3);
        r.key(&mut f, 5);
        assert!(r.settings_failed && r.fast_mode);
        for baseline in [454, 552, 586, 620, 675] {
            let line = &f[(baseline - 16) * WIDTH / 8..baseline * WIDTH / 8];
            assert!(line.iter().any(|&b| b != 0xff));
            for row in line.as_chunks::<{ WIDTH / 8 }>().0 {
                assert_eq!(&row[..2], &[0xff; 2]);
                assert_eq!(&row[row.len() - 2..], &[0xff; 2]);
            }
        }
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
    fs::write(folder.join("Book.xtc"), b"").unwrap();
    keys(&mut r, &mut frame, &[5]);
    assert_eq!(r.books.unsupported(), 1);
    assert_ne!(empty, frame);
    let one = frame;
    fs::write(card.0.join("Book.xtch"), b"").unwrap();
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
        fs::write(card.0.join(format!("{i}.xtc")), b"").unwrap();
    }
    let (mut r, mut frame) = card.init();
    assert_eq!((r.count(), r.books.unsupported()), (0, 6));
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
                keys(&mut r, &mut frame, &[down, left, back, ok]);
                assert_eq!(r.screen, Screen::Game);
                keys(&mut r, &mut frame, &[back, back]);
                assert_eq!((r.screen, r.empty_row), (Screen::Home, 0));
                assert_eq!(first, frame);
                r.key(&mut frame, right);
                let settings = frame;
                assert_ne!(first, settings);
                r.key(&mut frame, ok);
                assert_eq!(r.screen, Screen::ShelfMenu);
                r.key(&mut frame, back);
                assert_eq!(frame, settings);
                keys(&mut r, &mut frame, &[down, ok]);
                assert_eq!((r.empty_row, r.language), (2, (language + 1) % 3));
                keys(&mut r, &mut frame, &[up, up, ok]);
                assert_eq!((r.empty_row, r.checked_card), (0, true));
                keys(&mut r, &mut frame, &[7, back]);
                assert_eq!((r.screen, r.empty_row), (Screen::Home, 0));
                keys(&mut r, &mut frame, &[back, right, ok]);
                assert_eq!(r.screen, Screen::Shelf);
                keys(&mut r, &mut frame, &[down, up, ok]);
                assert!(r.checked_card);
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
            let base = (316 + row * 97 + 13) * 60;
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

/// Runs the real reader on isolated copies, with anonymous counters only.
/// FOLIOINK_X4_BOOKS must point at a *directory* of test books. Never mount
/// it as the reader's card: the firmware owns its cache and progress files.
#[test]
#[ignore = "requires a local directory of test books"]
fn native_books_on_test_card() {
    use std::time::Instant;
    let folder = std::env::var_os("FOLIOINK_X4_BOOKS").expect("set FOLIOINK_X4_BOOKS");
    let pages = std::env::var("FOLIOINK_X4_PAGES")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(32);
    let card = Card::new();
    let mut count = 0;
    let mut bytes = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let Ok(entry) = entry else {
            continue;
        };
        if !entry.file_type().is_ok_and(|ty| ty.is_file()) {
            continue;
        }
        let ext = entry
            .path()
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "txt" | "fb2" | "epub" | "opub" | "zip" | "fbz"
        ) {
            continue;
        }
        let dest = card.0.join("books").join(format!("{count:04}.{ext}"));
        bytes += fs::copy(entry.path(), dest).unwrap();
        count += 1;
    }
    let start = Instant::now();
    let (mut r, mut frame) = card.init();
    eprintln!(
        "X4 count={count} bytes={bytes} scan_us={} reader_bytes={} shelf_bytes={}",
        start.elapsed().as_micros(),
        size_of::<Reader>(),
        size_of::<Books>()
    );
    assert!(count > 0);
    assert_eq!(r.count(), count);
    let only = std::env::var("FOLIOINK_X4_INDEX")
        .ok()
        .and_then(|s| s.parse::<usize>().ok());
    let mut failures = 0;
    let mut total = 0;
    for i in 0..r.count() {
        if only.is_some_and(|n| n != i) {
            continue;
        }
        r.screen = Screen::Shelf;
        r.selected = i;
        let format = r.books.format(i);
        let opened = Instant::now();
        r.key(&mut frame, 5);
        let cold = opened.elapsed().as_micros();
        let available = r.books.size().saturating_sub(r.books.base());
        let start = Instant::now();
        let mut turns = 0;
        while r.screen == Screen::Reading && turns < pages {
            let before = r.page.start;
            r.key(&mut frame, 2);
            if before == r.page.start {
                break;
            }
            turns += 1;
        }
        let elapsed = start.elapsed().as_micros();
        let last = r.page.start;
        let read = r.screen == Screen::Reading && !r.progress_failed;
        if !read {
            eprintln!(
                "X4 id={i} read_failed start={} next={} base={} available={}",
                last,
                r.page.next,
                r.books.base(),
                r.books.size()
            );
        }
        r.key(&mut frame, 6);
        let reopened = Instant::now();
        r.key(&mut frame, 5);
        let warm = reopened.elapsed().as_micros();
        let resume = r.screen == Screen::Reading && r.page.start == last;
        let mut success = read && resume;
        if turns > 0 && success {
            r.key(&mut frame, 1);
            success &= r.screen == Screen::Reading && r.page.start < last;
            r.key(&mut frame, 2);
            success &= r.screen == Screen::Reading && r.page.start == last;
        }
        failures += usize::from(!success);
        total += turns;
        eprintln!(
            "X4 id={i} format={format} ok={success} read={read} resume={resume} first_bytes={available} cold_us={cold} turns={turns} turns_us={elapsed} resume_us={warm}"
        );
        r.key(&mut frame, 6);
    }
    eprintln!("X4 books={count} errors={failures} turns={total}");
    assert_eq!(failures, 0);
}

// One valid BFPE v3 chapter, three text runs. Force a Cyrillic character to
// cross the temporary 8 KiB boundary exactly one window past the jump target.
#[test]
fn opub_page_window_ending_mid_scalar_at_a_cache_boundary_is_not_eof() {
    const WIDTH: usize = 4096;
    const TEXT: usize = WIDTH - 28;
    const RUNS: usize = 3;
    let body = WIDTH * RUNS + 20 + 8 * RUNS;
    let desc = 256 + body;
    let mut data = vec![0; desc + 68];
    fn put(data: &mut [u8], at: usize, v: usize) {
        data[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    }
    let size = data.len();
    for (pos, value) in [
        (0, 36),
        (36, 28),
        (64, desc + 60),
        (68, 8),
        (96, size),
        (256 + WIDTH * RUNS, 1),
        (256 + WIDTH * RUNS + 16, RUNS),
        (desc, 4),
        (desc + 12, 256),
        (desc + 16, body),
        (desc + 20, WIDTH * RUNS),
        (desc + 24, 20),
        (desc + 44, WIDTH * RUNS + 20),
        (desc + 48, 8 * RUNS),
        (desc + 52, 1),
        (desc + 56, RUNS),
        (desc + 60, desc),
        (desc + 64, 60),
    ] {
        put(&mut data, pos, value);
    }
    data[40..48].copy_from_slice(b"\0\x01\0\x03BFPE");
    for i in 0..RUNS {
        let start = 256 + WIDTH * i;
        for pos in [0, 12, 20] {
            put(&mut data, start + pos, 4);
        }
        data[start + 11] = 1;
        put(&mut data, start + 24, TEXT);
        data[start + 28..start + WIDTH].fill(b'a');
        let table = 256 + WIDTH * RUNS + 20 + i * 8;
        put(&mut data, table, i * WIDTH);
        put(&mut data, table + 4, WIDTH);
    }
    let cut = 256 + WIDTH * 2 + 28 + (8191 - TEXT * 2);
    data[cut..cut + 2].copy_from_slice("Ә".as_bytes());
    let card = Card::new();
    card.put("Window.opub", data);
    let (mut r, mut frame) = card.init();
    r.key(&mut frame, 5);
    assert_eq!(r.screen, Screen::Reading);
    assert_eq!(r.books.size(), 8192);
    r.jump(4096);
    assert_eq!(r.screen, Screen::Reading);
    assert!(r.books.size() > 8192);
    let mut scalar = [0; 2];
    assert_eq!(r.books.read(8191, &mut scalar), 2);
    assert_eq!(&scalar, "Ә".as_bytes());
    while r.page.next < r.books.size() {
        let previous = r.page.start;
        r.key(&mut frame, 2);
        assert_eq!(r.screen, Screen::Reading);
        assert!(r.page.start > previous);
    }
}

#[test]
fn loaded_shelves_and_reader_keep_four_physical_switches_across_remaps() {
    let card = Card::new();
    for n in 0..10 {
        card.put(&format!("Book {n}.txt"), novel());
    }
    let (mut r, mut frame) = card.init();
    r.key(&mut frame, 5);
    assert_eq!(r.screen, Screen::Reading);
    for lang in 0..LANGUAGE.len() {
        r.language = lang;
        for (screen, theme) in [
            (Screen::Reading, Theme::Reading),
            (Screen::Shelf, Theme::Reading),
            (Screen::Home, Theme::Reading),
            (Screen::Home, Theme::Shelf),
            (Screen::Home, Theme::Classic),
        ] {
            r.screen = screen;
            r.theme = theme;
            r.bindings = 0;
            r.render(&mut frame);
            let normal = frame;
            let pixel =
                |data: &Frame, x: usize, y: usize| data[y * 60 + x / 8] & (0x80 >> (x & 7)) == 0;
            let left = [10, 120, 258, 368];
            for x in left {
                assert!(pixel(&normal, x + 50, 754));
                assert!(!pixel(&normal, x, 754));
                assert!(pixel(&normal, x, 799));
                assert!(!pixel(&normal, x + 50, 799));
            }
            for binding in 1..16 {
                r.bindings = binding;
                r.render(&mut frame);
                for (i, x) in left.into_iter().enumerate() {
                    if i >= 2 && binding & 1 != 0 && screen != Screen::Reading {
                        // Page controls are inactive on the single Recent screen.
                        let recent = screen == Screen::Home && theme == Theme::Reading;
                        assert_eq!(pixel(&frame, x + 50, 754), !recent);
                        if recent {
                            assert!(pixel(&frame, x + 50, 788));
                        } else {
                            assert!(
                                (766..787).any(|y| (3..99).any(
                                    |dx| pixel(&frame, x + dx, y) != pixel(&normal, x + dx, y)
                                ))
                            );
                        }
                        continue;
                    }
                    // Compare the whole raster of the actual action, including
                    // labels on the non-byte-aligned physical switch positions.
                    let swap = if i < 2 { binding & 8 } else { binding & 2 };
                    let source = left[i ^ usize::from(swap != 0)];
                    for y in 754..800 {
                        for dx in 0..102 {
                            assert_eq!(pixel(&frame, x + dx, y), pixel(&normal, source + dx, y));
                        }
                    }
                }
            }
        }
    }
}

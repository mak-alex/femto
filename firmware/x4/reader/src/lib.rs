//! Experimental FolioInk reader for the original Xteink X4 (ESP32-C3).
//! The ESP-IDF board task owns the framebuffer and calls the ABI serially.
#![cfg_attr(target_os = "none", no_std)]
mod books;
mod dashboard;
mod games;
mod graphics;
mod home;
mod pages;
mod view;

use books::Books;
use games::Game;
pub use graphics::{FRAME_SIZE, Frame, HEIGHT, WIDTH};
use home::{Recent, Theme, step};
use pages::Page;

const PER_SCREEN: usize = 7;
const LANGUAGE: [&str; 3] = ["English", "Русский", "Қазақша"];
// FIX2 stores the index. Keep every previous index, including default 0.
const AUTO_REFRESH: u8 = 255;
const REFRESH_INTERVALS: [u8; 5] = [10, 15, 1, 5, AUTO_REFRESH];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Indicator {
    Voltage,
    Language,
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Home,
    Shelf,
    Sections,
    Controls,
    Display,
    Game,
    Reading,
    ShelfMenu,
    BookMenu,
    Invalid,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Games,
    Library,
    Settings,
    Theme,
    Cover,
    TitleLength,
    Controls,
    Display,
    RefreshInterval,
    Indicator,
    ClearScreen,
    RefreshSpeed,
    SwapGroups,
    FrontDirection,
    SideDirection,
    ConfirmKey,
    ResetKeys,
    Priority,
    Size,
    Language,
    Refresh,
    Bookmark,
    GoTo,
    Beginning,
    Shelf,
}

const EMPTY_ACTIONS: &[Action] = &[Action::Refresh, Action::Settings, Action::Language];
const SECTIONS: &[Action] = &[
    Action::Games,
    Action::Library,
    Action::Settings,
    Action::Refresh,
];
const SHELF_MENU: &[Action] = &[
    Action::Size,
    Action::Language,
    Action::Theme,
    Action::Cover,
    Action::TitleLength,
    Action::Controls,
    Action::Priority,
    Action::Display,
    Action::Refresh,
];
const DISPLAY_MENU: &[Action] = &[
    Action::RefreshInterval,
    Action::Indicator,
    Action::ClearScreen,
    Action::RefreshSpeed,
];
const CONTROLS: &[Action] = &[
    Action::SwapGroups,
    Action::FrontDirection,
    Action::SideDirection,
    Action::ConfirmKey,
    Action::ResetKeys,
];
const BOOK_MENU: &[Action] = &[
    Action::Size,
    Action::Language,
    Action::Bookmark,
    Action::GoTo,
    Action::Beginning,
    Action::Shelf,
    Action::ClearScreen,
];
const NO_MARK: &[Action] = &[
    Action::Size,
    Action::Language,
    Action::Bookmark,
    Action::Beginning,
    Action::Shelf,
    Action::ClearScreen,
];

pub struct Reader {
    books: Books,
    page: Page,
    screen: Screen,
    reading_parent: Screen,
    shelf_parent: Screen,
    settings_parent: Screen,
    game_parent: Screen,
    empty_row: usize,
    checked_card: bool,
    home_row: usize,
    preferred: Option<usize>,
    theme: Theme,
    cover: bool,
    cover_id: Option<u64>,
    cover_present: bool,
    cover_data: [u8; 768],
    long_titles: bool,
    bindings: u8,
    priority: usize,
    battery: u16,
    indicator: Indicator,
    interval: usize,
    fast_mode: bool,
    clear_pending: bool,
    recent: [Recent; 3],
    game: Game,
    selected: usize,
    option: usize,
    size: usize,
    language: usize,
    mounted: bool,
    scanned: bool,
    stored_settings: Option<u64>,
    settings_failed: bool,
    game_failed: bool,
    progress_failed: bool,
    pending_mark: Option<u32>,
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Reader {
    pub const fn new() -> Self {
        Self {
            books: Books::new(),
            page: Page::new(),
            screen: Screen::Home,
            reading_parent: Screen::Home,
            shelf_parent: Screen::Home,
            settings_parent: Screen::Home,
            game_parent: Screen::Sections,
            empty_row: 0,
            checked_card: false,
            home_row: 0,
            preferred: None,
            theme: Theme::Reading,
            cover: false,
            cover_id: None,
            cover_present: false,
            cover_data: [0; 768],
            long_titles: true,
            bindings: 0,
            priority: 0,
            battery: 0,
            indicator: Indicator::Voltage,
            interval: 0,
            fast_mode: false,
            clear_pending: false,
            recent: [Recent { id: 0, percent: 0 }; 3],
            game: Game::new(),
            selected: 0,
            option: 0,
            size: 1,
            language: 0,
            mounted: false,
            scanned: false,
            stored_settings: None,
            settings_failed: false,
            game_failed: false,
            progress_failed: false,
            pending_mark: None,
        }
    }

    /// Preview and tests run against an isolated directory with the same layout.
    #[cfg(not(target_os = "none"))]
    pub fn set_root(&mut self, root: &str) {
        self.books.set_root(root);
    }

    /// The simulator must supply its own disposable copy of the SD card.
    #[cfg(not(target_os = "none"))]
    pub fn set_card(&mut self, path: &str) {
        self.books.set_card(path);
    }

    pub fn init(&mut self, frame: &mut Frame, sd_ready: bool) {
        self.mounted = sd_ready;
        self.screen = Screen::Home;
        self.selected = 0;
        self.home_row = 0;
        self.empty_row = 0;
        self.checked_card = false;
        self.preferred = None;
        self.settings_failed = false;
        self.game_failed = false;
        self.progress_failed = false;
        self.game = Game::new();
        self.scanned = sd_ready && self.books.scan();
        self.cover_id = None;
        self.clear_pending = false;
        self.battery = 0;
        self.load_settings();
        self.sample_header();
        if self.scanned
            && let Some(data) = self.books.load_game()
        {
            self.game.restore(&data);
        }
        self.render(frame);
    }

    /// Read once per submitted frame. Zero is a one-shot request to clean
    /// even if a menu command left all pixels unchanged. 255 lets the panel
    /// driver choose using the regions changed since the previous clean.
    pub fn refresh_interval(&mut self) -> u8 {
        if core::mem::take(&mut self.clear_pending) {
            0
        } else {
            REFRESH_INTERVALS[self.interval]
        }
    }

    #[cfg(any(test, target_os = "none"))]
    fn update_battery(&mut self, mv: u16) {
        // Hysteresis is relative to the displayed value, so small changes
        // accumulate without making the hundredths digit flicker.
        if mv == 0 || self.battery.abs_diff(mv) >= 40 {
            self.battery = mv;
        }
    }

    fn sample_header(&mut self) {
        #[cfg(target_os = "none")]
        if self.indicator == Indicator::Voltage
            && matches!(self.screen, Screen::Home | Screen::Shelf | Screen::Display)
        {
            self.update_battery(board::battery_mv());
        }
    }

    fn scan(&mut self) {
        let selected = self.books.file_key(self.selected);
        self.scanned = self.mounted && self.books.scan();
        self.selected = self.find(selected).unwrap_or(0);
        self.preferred = None;
        self.cover_id = None;
        self.prune();
    }

    fn count(&self) -> usize {
        if self.scanned { self.books.len() } else { 0 }
    }

    fn action(&self, option: usize) -> Action {
        let index = if self.screen == Screen::Sections {
            match option {
                0 => self.priority,
                n if n <= self.priority => n - 1,
                n => n,
            }
        } else {
            option
        };
        self.menu()[index]
    }

    fn return_to(&mut self, target: Screen, item: Action) {
        self.screen = target;
        self.option = if matches!(target, Screen::Sections | Screen::ShelfMenu) {
            (0..self.menu().len())
                .find(|&i| self.action(i) == item)
                .unwrap_or(0)
        } else {
            0
        };
    }

    fn menu(&self) -> &'static [Action] {
        match self.screen {
            Screen::Sections => SECTIONS,
            Screen::ShelfMenu => SHELF_MENU,
            Screen::Controls => CONTROLS,
            Screen::Display => DISPLAY_MENU,
            _ if self.books.bookmark().is_none() => NO_MARK,
            _ => BOOK_MENU,
        }
    }

    fn show(&mut self, target: Screen, option: usize) {
        self.screen = target;
        self.option = option;
    }

    fn show_settings(&mut self) {
        self.settings_parent = self.screen;
        self.show(Screen::ShelfMenu, 0);
    }

    fn show_library(&mut self) {
        self.shelf_parent = self.screen;
        self.preferred = None;
        self.show(Screen::Shelf, 0);
    }

    fn open(&mut self) {
        if self.screen == Screen::Home && self.theme == Theme::Reading {
            if self.home_row == self.home_books() {
                self.show_library();
                return;
            }
            self.selected = self.find(self.recent[self.home_row].id).unwrap_or(0);
        }
        self.reading_parent = self.screen;
        if !self.books.open(self.selected) {
            self.screen = Screen::Invalid;
            return;
        }
        let pos = self.books.saved_position();
        self.progress_failed = false;
        self.jump(pos);
        if self.screen == Screen::Reading {
            self.remember();
            self.settings();
            if self.reading_parent == Screen::Home && self.theme == Theme::Reading {
                self.home_row = 0;
            } else if self.reading_parent == Screen::Shelf && self.shelf_parent == Screen::Home {
                self.home_row = self.home_books();
            }
        }
    }

    fn jump(&mut self, pos: u32) {
        self.screen = if self.page.jump(&mut self.books, pos, self.size).is_some() {
            Screen::Reading
        } else {
            Screen::Invalid
        };
    }

    fn leave_book(&mut self) {
        self.books.close();
        self.screen = self.reading_parent;
        self.settings();
    }

    /// The board handles the power button separately from the remappable keys.
    /// Retain the live page, file, menu focus and game panel during light sleep.
    pub fn standby(&mut self, frame: &mut Frame, poweroff: bool) {
        let reading = matches!(self.screen, Screen::Reading | Screen::BookMenu);
        if self.scanned {
            // Turns, bookmarks and game choices are synchronous. Only retry
            // failed writes. The home progress counter may still need saving.
            if self.progress_failed && reading {
                self.persist(self.pending_mark);
            }
            if self.game_failed {
                self.game_failed = !self.books.save_game(&self.game.encode());
            }
            if poweroff || reading || self.settings_failed {
                self.settings();
            }
        }
        self.power_screen(frame, poweroff);
    }

    /// Light sleep preserves RAM and the mounted volume. Do not rescan the
    /// card, replay the last key or allocate a second 48 KB frame on wake.
    pub fn resume(&mut self, frame: &mut Frame) {
        self.render(frame);
    }

    /// After standby(true), release the SD file before unmounting the card.
    pub fn suspend(&mut self) {
        self.books.close();
        self.screen = Screen::Home;
        self.mounted = false;
        self.scanned = false;
    }

    fn persist(&mut self, mark: Option<u32>) {
        self.progress_failed = !self.books.save(self.page.start, mark);
        if self.progress_failed {
            self.pending_mark = mark;
        } else {
            self.remember();
        }
    }

    fn choose(&mut self, action: Action) {
        match action {
            Action::Priority => {
                self.priority = (self.priority + 1) % SECTIONS.len();
                self.settings();
            }
            Action::Games => {
                self.game_parent = self.screen;
                self.show(Screen::Game, 0);
            }
            Action::Library => self.show_library(),
            Action::Settings => self.show_settings(),
            Action::Theme => {
                self.theme = match self.theme {
                    Theme::Reading => Theme::Shelf,
                    Theme::Shelf => Theme::Classic,
                    Theme::Classic => Theme::Reading,
                };
                self.home_row = 0;
                self.preferred = None;
                self.selected = self.current();
                self.settings();
            }
            Action::Cover => {
                self.cover = !self.cover;
                self.cover_id = None;
                self.settings();
            }
            Action::TitleLength => {
                self.long_titles = !self.long_titles;
                self.settings();
            }
            Action::Controls => self.show(Screen::Controls, 0),
            Action::Display => self.show(Screen::Display, 0),
            Action::RefreshInterval => {
                self.interval = (self.interval + 1) % REFRESH_INTERVALS.len();
                self.settings();
            }
            Action::Indicator => {
                self.indicator = match self.indicator {
                    Indicator::Voltage => Indicator::Language,
                    Indicator::Language => Indicator::Hidden,
                    Indicator::Hidden => Indicator::Voltage,
                };
                self.settings();
            }
            Action::ClearScreen => {
                self.clear_pending = true;
                if self.screen == Screen::BookMenu {
                    self.show(Screen::Reading, 0);
                }
            }
            Action::RefreshSpeed => {
                self.fast_mode = !self.fast_mode;
                self.settings();
            }
            Action::SwapGroups
            | Action::FrontDirection
            | Action::SideDirection
            | Action::ConfirmKey => {
                self.bindings ^= 1 << self.option;
                self.settings();
            }
            Action::ResetKeys => {
                self.bindings = 0;
                self.settings();
            }
            Action::Size => {
                self.size = (self.size + 1) % 3;
                self.settings();
                if self.screen == Screen::BookMenu
                    && self
                        .page
                        .jump(&mut self.books, self.page.start, self.size)
                        .is_none()
                {
                    self.screen = Screen::Invalid;
                }
            }
            Action::Language => {
                self.language = (self.language + 1) % 3;
                self.settings();
            }
            Action::Refresh => {
                self.scan();
                self.checked_card = self.count() == 0;
                if self.screen != Screen::Shelf {
                    self.screen = Screen::Home;
                }
            }
            Action::Bookmark => {
                let mark =
                    (self.books.bookmark() != Some(self.page.start)).then_some(self.page.start);
                self.persist(mark);
                self.screen = Screen::Reading;
            }
            action @ (Action::GoTo | Action::Beginning) => {
                let target = if action == Action::Beginning {
                    0
                } else {
                    self.books.bookmark().unwrap_or(0)
                };
                self.jump(target);
                if self.screen == Screen::Reading {
                    self.persist(self.books.bookmark());
                }
            }
            Action::Shelf => self.leave_book(),
        }
    }

    /// Front left/right, side up/down, confirm, back. Key 7 is the virtual
    /// settings shortcut provided by the simulator and USB debug console.
    pub fn key(&mut self, frame: &mut Frame, key: u8) {
        if !(1..=7).contains(&key) {
            return;
        }
        self.apply_key(key);
        self.render(frame);
    }

    // On these screens every mapping of the four direction buttons only
    // moves focus, so the first of two queued moves needs no intermediate
    // render. Keep page turns, gameplay, errors and clean requests separate.
    #[cfg(any(test, target_os = "none"))]
    fn can_coalesce(&self) -> bool {
        !self.settings_failed
            && !self.game_failed
            && !self.progress_failed
            && !self.checked_card
            && !self.clear_pending
            && matches!(
                self.screen,
                Screen::Home
                    | Screen::Shelf
                    | Screen::BookMenu
                    | Screen::ShelfMenu
                    | Screen::Sections
                    | Screen::Controls
                    | Screen::Display
            )
    }

    // While the panel stays powered, a direction press must be bounded
    // and avoid the shared SD bus. Home can fetch a cover during render.
    #[cfg(any(test, target_os = "none"))]
    fn can_burst(&self) -> bool {
        self.screen != Screen::Home && self.can_coalesce()
    }

    fn apply_key(&mut self, key: u8) {
        let key = self.mapped(key);
        let forward = key == 2 || key == 4;
        let before = (self.screen, self.indicator);
        match self.screen {
            Screen::Home | Screen::Shelf => match key {
                1..=4 if self.count() == 0 => {
                    self.empty_row = step(self.empty_row, EMPTY_ACTIONS.len(), forward);
                    self.checked_card = false;
                }
                1..=4 => self.move_focus(key),
                5 if self.count() == 0 => self.choose(EMPTY_ACTIONS[self.empty_row]),
                5 => self.open(),
                6 if self.screen == Screen::Home => self.show(Screen::Sections, 0),
                6 => self.return_to(self.shelf_parent, Action::Library),
                7 => self.show_settings(),
                _ => {}
            },
            Screen::Game => {
                let previous = self.game.encode();
                let exit = key == 7 || self.game.input(key);
                let state = self.game.encode();
                if previous != state {
                    self.game_failed = !self.scanned || !self.books.save_game(&state);
                }
                if exit {
                    self.return_to(self.game_parent, Action::Games);
                }
            }
            Screen::Reading => match key {
                1..=4 => {
                    if self
                        .page
                        .turn(&mut self.books, forward, self.size)
                        .is_some()
                    {
                        self.books.event(3);
                        self.persist(self.books.bookmark());
                    } else {
                        self.books.event(2);
                        self.screen = Screen::Invalid;
                    }
                }
                6 => self.leave_book(),
                _ => {
                    self.screen = Screen::BookMenu;
                    self.option = 0;
                }
            },
            Screen::BookMenu
            | Screen::ShelfMenu
            | Screen::Sections
            | Screen::Controls
            | Screen::Display => match key {
                1..=4 => self.option = step(self.option, self.menu().len(), forward),
                5 => self.choose(self.action(self.option)),
                _ => match self.screen {
                    Screen::BookMenu => self.show(Screen::Reading, 0),
                    Screen::ShelfMenu => self.return_to(self.settings_parent, Action::Settings),
                    Screen::Display => self.return_to(Screen::ShelfMenu, Action::Display),
                    Screen::Controls => self.return_to(Screen::ShelfMenu, Action::Controls),
                    _ => self.show(Screen::Home, 0),
                },
            },
            Screen::Invalid => self.leave_book(),
        }
        if before != (self.screen, self.indicator) {
            self.sample_header();
        }
    }
}

#[cfg(target_os = "none")]
mod board {
    use super::*;
    use core::ptr;
    unsafe extern "C" {
        fn x4_battery_mv() -> u16;
    }
    static mut READER: Reader = Reader::new();
    static mut DISPLAY: *mut Frame = ptr::null_mut();

    pub(super) fn battery_mv() -> u16 {
        // SAFETY: The board initializes its ADC before starting the reader.
        unsafe { x4_battery_mv() }
    }

    /// # Safety
    /// Only the display task may consume a refresh request, between calls.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_refresh_interval() -> u8 {
        // SAFETY: Same serialized task as init and key.
        unsafe { (&mut *ptr::addr_of_mut!(READER)).refresh_interval() }
    }

    /// # Safety
    /// Only the display task may read this preference, between reader calls.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_fast_mode() -> bool {
        // SAFETY: The board serializes all access to READER.
        unsafe { (*ptr::addr_of!(READER)).fast_mode }
    }

    /// # Safety
    /// The board must provide a writable, persistent 48,000-byte frame. The
    /// same task owns all calls and the panel must finish DMA between calls.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_init(frame: *mut u8, sd_ready: bool) {
        // SAFETY: All entry points are serialized by the single ESP-IDF task.
        unsafe {
            DISPLAY = frame.cast();
            if let Some(display) = DISPLAY.as_mut() {
                let reader = &mut *ptr::addr_of_mut!(READER);
                reader.init(display, sd_ready);
            }
        }
    }

    /// # Safety
    /// Invoke only on the task and persistent storage established by init.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_key(key: u8) {
        // SAFETY: The display is never retained by safe Rust between calls.
        unsafe {
            if let Some(display) = DISPLAY.as_mut() {
                let reader = &mut *ptr::addr_of_mut!(READER);
                reader.key(display, key);
            }
        }
    }

    /// # Safety
    /// Query on the same serialized display task that submits the two moves.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_can_coalesce() -> bool {
        // SAFETY: No reader call may overlap this query.
        unsafe { (&*ptr::addr_of!(READER)).can_coalesce() }
    }

    /// # Safety
    /// Query from the display task. The board checks fast mode separately.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_can_burst() -> bool {
        // SAFETY: No reader call may overlap this query.
        unsafe { (&*ptr::addr_of!(READER)).can_burst() }
    }

    /// # Safety
    /// Submit two directions (1..=4) immediately after a successful query.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_move_pair(first: u8, second: u8) {
        // SAFETY: Same ownership of the initialized display as folioink_x4_key.
        unsafe {
            if let Some(display) = DISPLAY.as_mut() {
                let reader = &mut *ptr::addr_of_mut!(READER);
                reader.apply_key(first);
                reader.key(display, second);
            }
        }
    }

    /// # Safety
    /// Called by the display task before the last refresh, with DMA idle.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_standby(poweroff: bool) {
        // SAFETY: Same ownership of the initialized display as folioink_x4_key.
        unsafe {
            if let Some(display) = DISPLAY.as_mut() {
                (&mut *ptr::addr_of_mut!(READER)).standby(display, poweroff);
            }
        }
    }

    /// # Safety
    /// Light sleep must have retained the initialized frame and SD mount.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_resume() {
        // SAFETY: The display task resumes before accepting any new input.
        unsafe {
            if let Some(display) = DISPLAY.as_mut() {
                (&mut *ptr::addr_of_mut!(READER)).resume(display);
            }
        }
    }

    /// # Safety
    /// Call after standby(true) once the display task is idle, before unmount.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_suspend() {
        // SAFETY: The task serializes access and will call init after waking.
        unsafe {
            DISPLAY = ptr::null_mut();
            (&mut *ptr::addr_of_mut!(READER)).suspend();
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unsafe extern "C" {
            fn abort() -> !;
        }
        // SAFETY: The ESP-IDF runtime supplies the non-returning C abort.
        unsafe { abort() }
    }
}

#[cfg(test)]
mod tests;

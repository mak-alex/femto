//! Experimental FolioInk reader for the original Xteink X4 (ESP32-C3).
//! The ESP-IDF board task owns the framebuffer and calls the ABI serially.
#![cfg_attr(target_os = "none", no_std)]
mod books;
mod graphics;
mod pages;
mod view;

use books::Books;
pub use graphics::{FRAME_SIZE, Frame, HEIGHT, WIDTH};
use pages::Page;

const PER_SCREEN: usize = 7;
const LANGUAGE: [&str; 3] = ["English", "Русский", "Қазақша"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Shelf,
    Reading,
    ShelfMenu,
    BookMenu,
    Invalid,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Size,
    Language,
    Refresh,
    Bookmark,
    GoTo,
    Beginning,
    Shelf,
}

const SHELF_MENU: &[Action] = &[Action::Size, Action::Language, Action::Refresh];
const BOOK_MENU: &[Action] = &[
    Action::Size,
    Action::Language,
    Action::Bookmark,
    Action::GoTo,
    Action::Beginning,
    Action::Shelf,
];
const NO_MARK: &[Action] = &[
    Action::Size,
    Action::Language,
    Action::Bookmark,
    Action::Beginning,
    Action::Shelf,
];

pub struct Reader {
    books: Books,
    page: Page,
    screen: Screen,
    selected: usize,
    option: usize,
    size: usize,
    language: usize,
    mounted: bool,
    scanned: bool,
    settings_failed: bool,
    progress_failed: bool,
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
            screen: Screen::Shelf,
            selected: 0,
            option: 0,
            size: 1,
            language: 0,
            mounted: false,
            scanned: false,
            settings_failed: false,
            progress_failed: false,
        }
    }

    /// Preview and tests run against an isolated directory with the same layout.
    #[cfg(not(target_os = "none"))]
    pub fn set_root(&mut self, root: &str) {
        self.books.set_root(root);
    }

    pub fn init(&mut self, frame: &mut Frame, sd_ready: bool) {
        self.mounted = sd_ready;
        self.screen = Screen::Shelf;
        self.selected = 0;
        self.settings_failed = false;
        self.progress_failed = false;
        self.language = 0;
        self.size = 1;
        self.scan();
        let mut settings = [0; 8];
        if self.scanned
            && self.books.read_settings(&mut settings) == settings.len()
            && &settings[..4] == b"FIX1"
            && settings[4] < 3
            && settings[5] < 3
            && settings[6] == !settings[4]
            && settings[7] == !settings[5]
        {
            self.size = settings[4] as usize;
            self.language = settings[5] as usize;
        }
        self.render(frame);
    }

    fn scan(&mut self) {
        self.scanned = self.mounted && self.books.scan();
        self.selected = self.selected.min(self.count().saturating_sub(1));
    }

    fn count(&self) -> usize {
        if self.scanned { self.books.len() } else { 0 }
    }

    fn settings(&mut self) {
        let size = self.size as u8;
        let lang = self.language as u8;
        self.settings_failed = !self.scanned
            || !self
                .books
                .save_settings(&[b'F', b'I', b'X', b'1', size, lang, !size, !lang]);
    }

    fn menu(&self) -> &'static [Action] {
        if self.screen == Screen::ShelfMenu {
            SHELF_MENU
        } else if self.books.bookmark().is_none() {
            NO_MARK
        } else {
            BOOK_MENU
        }
    }

    fn open(&mut self) {
        if self.count() == 0 {
            self.scan();
            return;
        }
        if !self.books.open(self.selected) {
            self.screen = Screen::Invalid;
            return;
        }
        let pos = self.books.saved_position();
        self.progress_failed = false;
        self.jump(pos);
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
        self.screen = Screen::Shelf;
    }

    /// Release the SD file before the ESP-IDF task unmounts its filesystem.
    /// Page turns and bookmarks have already completed their synchronous writes.
    pub fn suspend(&mut self) {
        self.leave_book();
        self.mounted = false;
        self.scanned = false;
    }

    fn persist(&mut self, mark: Option<u32>) {
        self.progress_failed = !self.books.save(self.page.start, mark);
    }

    fn choose(&mut self) {
        match self.menu()[self.option] {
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
                self.screen = Screen::Shelf;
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

    /// Front left/right, side up/down, confirm, back, short power. A long
    /// power press belongs to the platform and never enters the reader.
    pub fn key(&mut self, frame: &mut Frame, key: u8) {
        if !(1..=7).contains(&key) {
            return;
        }
        let forward = key == 2 || key == 4;
        match self.screen {
            Screen::Shelf => match key {
                1..=4 => {
                    let delta = if key <= 2 { 1 } else { PER_SCREEN };
                    let last = self.count().saturating_sub(1);
                    self.selected = if forward {
                        (self.selected + delta).min(last)
                    } else {
                        self.selected.saturating_sub(delta)
                    };
                }
                5 => self.open(),
                _ => {
                    self.screen = Screen::ShelfMenu;
                    self.option = 0;
                }
            },
            Screen::Reading => match key {
                1..=4 => {
                    if self
                        .page
                        .turn(&mut self.books, forward, self.size)
                        .is_some()
                    {
                        self.persist(self.books.bookmark());
                    } else {
                        self.screen = Screen::Invalid;
                    }
                }
                6 => self.leave_book(),
                _ => {
                    self.screen = Screen::BookMenu;
                    self.option = 0;
                }
            },
            Screen::BookMenu | Screen::ShelfMenu => match key {
                1..=4 => {
                    let n = self.menu().len();
                    self.option = (self.option + if forward { 1 } else { n - 1 }) % n;
                }
                5 => self.choose(),
                _ => {
                    self.screen = if self.screen == Screen::BookMenu {
                        Screen::Reading
                    } else {
                        Screen::Shelf
                    }
                }
            },
            Screen::Invalid => self.leave_book(),
        }
        self.render(frame);
    }
}

#[cfg(target_os = "none")]
mod board {
    use super::*;
    use core::ptr;
    static mut READER: Reader = Reader::new();
    static mut DISPLAY: *mut Frame = ptr::null_mut();

    /// # Safety
    /// The board must provide a writable, persistent 48,000-byte frame. The
    /// same task owns all calls and the panel must finish DMA between calls.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn folioink_x4_init(frame: *mut u8, sd_ready: bool) {
        // SAFETY: All entry points are serialized by the single ESP-IDF task.
        unsafe {
            DISPLAY = frame.cast();
            if let Some(display) = DISPLAY.as_mut() {
                (&mut *ptr::addr_of_mut!(READER)).init(display, sd_ready);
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
                (&mut *ptr::addr_of_mut!(READER)).key(display, key);
            }
        }
    }

    /// # Safety
    /// Call from the display task once it is idle, before unmounting the card.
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

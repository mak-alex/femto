use crate::graphics::{BODY, CAPTION, Canvas, Frame, TITLE, UI};
use crate::{
    Action, EMPTY_ACTIONS, Indicator, LANGUAGE, REFRESH_INTERVALS, Reader, SECTIONS, Screen, Theme,
};

impl Reader {
    pub(super) fn t(&self, en: &'static str, ru: &'static str, kk: &'static str) -> &'static str {
        [en, ru, kk][self.language]
    }
    fn library(&self) -> &'static str {
        self.t("Library", "Библиотека", "Кітапхана")
    }
    pub(super) fn partial_list(&self) -> &'static str {
        self.t("Partial list", "Неполный список", "Толық емес тізім")
    }
    fn menu_title(&self) -> &'static str {
        self.t("Menu", "Меню", "Мәзір")
    }
    pub(super) fn ok(&self) -> &'static str {
        if self.bindings & 8 == 0 {
            "OK"
        } else {
            self.t("Back", "Назад", "Артқа")
        }
    }
    pub(super) fn back(&self) -> &'static str {
        if self.bindings & 8 == 0 {
            self.t("Back", "Назад", "Артқа")
        } else {
            "OK"
        }
    }
    fn failed(&self) -> &'static str {
        self.t(
            "Not saved • Check SD",
            "Не сохранено • Проверьте SD",
            "Сақталмады • SD картасын тексеріңіз",
        )
    }

    pub(super) fn render(&mut self, frame: &mut Frame) {
        self.cache_cover();
        let mut d = Canvas(frame);
        d.clear();
        match self.screen {
            Screen::Reading => self.reading(&mut d),
            Screen::Home | Screen::Shelf => self.shelf(&mut d),
            Screen::ShelfMenu
            | Screen::BookMenu
            | Screen::Sections
            | Screen::Controls
            | Screen::Display => self.options(&mut d),
            Screen::Game => {
                self.game.draw(&mut d, self.language, self.bindings);
                if self.settings_failed {
                    d.rect(0, 725, 480, 40, true);
                    d.center(753, CAPTION, self.failed());
                }
            }
            Screen::Invalid => {
                d.brand(LANGUAGE[self.language]);
                d.center(
                    333,
                    TITLE,
                    self.t("Cannot open book", "Ошибка чтения", "Кітап ашылмады"),
                );
                d.center(
                    380,
                    UI,
                    self.t(
                        "Check the file and encoding.",
                        "Проверьте файл и кодировку.",
                        "Файл мен кодтаманы тексеріңіз.",
                    ),
                );
                d.center(421, UI, "UTF-8  •  TXT / FB2");
                d.rule(736);
                d.hint(20, self.ok(), self.library());
            }
        }
    }

    fn header(&self, d: &mut Canvas<'_>) {
        if self.indicator == Indicator::Hidden {
            d.brand("");
        } else if self.indicator == Indicator::Language || self.battery == 0 {
            d.brand(LANGUAGE[self.language]);
        } else {
            d.brand("");
            let mv = self.battery as usize;
            let digits = [
                b'0' + (mv / 1000) as u8,
                b'.',
                b'0' + ((mv / 100) % 10) as u8,
                b'0' + ((mv / 10) % 10) as u8,
                b' ',
                b'V',
            ];
            d.right(
                402,
                45,
                UI,
                core::str::from_utf8(&digits).unwrap_or(""),
                false,
            );
            d.rect(414, 25, 39, 23, false);
            d.rect(416, 27, 35, 19, true);
            d.rect(453, 31, 4, 11, false);
            d.rect(
                419,
                30,
                29 * mv.saturating_sub(3300).min(900) / 900,
                13,
                false,
            );
        }
    }

    fn shelf(&self, d: &mut Canvas<'_>) {
        self.header(d);
        if self.screen == Screen::Home && self.theme == Theme::Reading && self.count() > 0 {
            self.reading_home(d);
            return;
        }
        if self.count() == 0 {
            self.empty_shelf(d);
            return;
        }
        if self.books.truncated() {
            d.text(20, 108, UI, self.partial_list(), false);
        } else {
            d.text(20, 108, TITLE, self.library(), false);
        }
        self.list(d);
    }

    fn empty_shelf(&self, d: &mut Canvas<'_>) {
        let unsupported = self.books.unsupported();
        let epub = unsupported > 0 && self.books.epub_count() == unsupported;
        if !self.scanned {
            d.text(
                22,
                122,
                TITLE,
                self.t(
                    "SD card unavailable",
                    "Карта SD недоступна",
                    "SD картасы қолжетімсіз",
                ),
                false,
            );
            d.text(
                22,
                171,
                UI,
                self.t(
                    "Switch off and check the card.",
                    "Выключите X4 и проверьте карту.",
                    "X4-ті өшіріп, картаны тексеріңіз.",
                ),
                false,
            );
            d.text(
                22,
                209,
                CAPTION,
                self.t(
                    "You can play without saving.",
                    "Можно играть без сохранения.",
                    "Сақтамай ойнауға болады.",
                ),
                false,
            );
        } else {
            if unsupported > 0 {
                let heading = if epub {
                    self.t("On the card", "На карте", "Картада")
                } else {
                    self.t("Other formats", "Другие форматы", "Басқа пішімдер")
                };
                d.text(22, 122, TITLE, heading, false);
                let label = if epub { "EPUB" } else { "" };
                let width = UI.width(label);
                d.right(458, 122, UI, label, false);
                let mut digits = [0; 4];
                d.right(
                    448 - width,
                    122,
                    UI,
                    crate::graphics::digits(unsupported, &mut digits),
                    false,
                );
            } else {
                d.text(
                    22,
                    122,
                    TITLE,
                    self.t("No books yet", "Книг пока нет", "Кітап әлі жоқ"),
                    false,
                );
            }
            let line = if epub {
                self.t(
                    "Convert EPUB to TXT on a computer.",
                    "Преобразуйте EPUB в TXT на ПК.",
                    "EPUB-ты ПК-де TXT-ге ауыстырыңыз.",
                )
            } else if unsupported > 0 {
                self.t(
                    "Prepare TXT or FB2 on a computer.",
                    "На ПК подготовьте TXT или FB2.",
                    "ПК-де TXT не FB2 дайындаңыз.",
                )
            } else {
                self.t(
                    "Add books to the microSD card.",
                    "Скопируйте книги на microSD.",
                    "Кітаптарды microSD-ге көшіріңіз.",
                )
            };
            d.clipped(22, 171, UI, line, 438, false);
            d.text(
                22,
                210,
                CAPTION,
                self.t(
                    "TXT or FB2 in UTF-8, for example in",
                    "TXT или FB2 в UTF-8, например в папке",
                    "UTF-8 пішіміндегі TXT не FB2, мысалы",
                ),
                false,
            );
            d.text(22, 248, UI, "/folioink/books/", false);
        }

        for (i, &action) in EMPTY_ACTIONS.iter().enumerate() {
            let y = 278 + 87 * i;
            if i == self.empty_row {
                d.focus(y + 2, 83);
            } else if i + 1 != self.empty_row {
                d.rule(y + 86);
            }
            let (label, value) = match action {
                Action::Games => (
                    self.t("Play Viy", "Играть в «Вия»", "«Вий» ойынын ойнау"),
                    "›",
                ),
                Action::Settings => (self.t("Settings", "Настройки", "Баптаулар"), "›"),
                Action::Language => (self.t("Language", "Язык", "Тіл"), LANGUAGE[self.language]),
                _ => (
                    self.t(
                        "Refresh library",
                        "Обновить библиотеку",
                        "Кітапхананы жаңарту",
                    ),
                    "",
                ),
            };
            d.action_icon(action, y + 44);
            d.clipped(
                86,
                y + 52,
                UI,
                label,
                343usize.saturating_sub(UI.width(value)),
                false,
            );
            d.right(446, y + 52, UI, value, false);
        }
        if self.scanned && self.books.truncated() {
            d.center(666, CAPTION, self.partial_list());
        } else if self.scanned && self.settings_failed {
            d.center(666, CAPTION, self.failed());
        } else if EMPTY_ACTIONS[self.empty_row] == Action::Settings {
            d.center(
                666,
                CAPTION,
                self.t(
                    "You can also tap Power.",
                    "Ещё можно нажать кнопку питания.",
                    "Қуат түймесін де қысқа басуға болады.",
                ),
            );
        } else if self.checked_card {
            d.center(
                666,
                CAPTION,
                if self.scanned {
                    self.t(
                        "Checked • No TXT or FB2 found",
                        "Проверено • Нет TXT и FB2",
                        "Тексерілді • TXT пен FB2 жоқ",
                    )
                } else {
                    self.t(
                        "Restart the X4 with the card inserted.",
                        "Вставьте карту и перезапустите X4.",
                        "Картаны салып, X4-ті қайта қосыңыз.",
                    )
                },
            );
        } else {
            self.side_hint(d);
        }
        let select = if EMPTY_ACTIONS[self.empty_row] == Action::Language {
            self.t("Change", "Изменить", "Өзгерту")
        } else {
            self.t("Select", "Выбор", "Таңдау")
        };
        let back = if self.screen == Screen::Home {
            self.t("Sections", "Разделы", "Бөлімдер")
        } else {
            self.t("Return", "Вернуться", "Оралу")
        };
        self.menu_hints(d, select, back);
    }

    fn side_hint(&self, d: &mut Canvas<'_>) {
        d.center(
            673,
            CAPTION,
            self.t(
                "The side keys also move the focus.",
                "Боковые кнопки тоже двигают рамку.",
                "Бүйір түймелері де жақтауды жылжытады.",
            ),
        );
    }

    fn menu_hints(&self, d: &mut Canvas<'_>, select: &str, back: &str) {
        d.rule(693);
        // Keep each physical key over its switch. Only its caption changes
        // when users reverse the arrow pair or swap OK and Back.
        for (i, physical) in [5, 6, 1, 2].into_iter().enumerate() {
            let cx = 60 + 120 * i;
            let action = match self.mapped(physical) {
                5 => select,
                6 => back,
                1 | 3 => self.t("Up", "Вверх", "Жоғары"),
                _ => self.t("Down", "Вниз", "Төмен"),
            };
            d.front_key(cx, physical, self.t("Back", "Назад", "Артқа"));
            d.text(
                cx - CAPTION.width(action).min(112) / 2,
                779,
                CAPTION,
                action,
                false,
            );
        }
    }

    fn reading(&self, d: &mut Canvas<'_>) {
        let marked = self
            .books
            .bookmark()
            .is_some_and(|p| p >= self.page.start && p < self.page.next);
        d.clipped(
            24,
            33,
            CAPTION,
            self.books.title(self.selected),
            if marked { 390 } else { 430 },
            false,
        );
        if marked {
            d.bookmark(432, 11);
        }
        d.rule(48);
        self.page.draw(d, self.size);
        let length = self.books.size() as u64;
        let position = if self.page.next == self.books.size() {
            length
        } else {
            self.page.start as u64
        };
        d.rect(20, 747, 440, 1, false);
        d.rect(20, 745, (440 * position / length) as usize, 5, false);
        if self.progress_failed {
            d.center(782, CAPTION, self.failed());
            return;
        }
        d.hint(20, self.ok(), self.menu_title());
        d.hint(172, self.back(), self.library());
        d.number(435, 779, (100 * position / length) as usize, false);
        d.text(441, 779, CAPTION, "%", false);
    }

    fn options(&self, d: &mut Canvas<'_>) {
        if self.screen == Screen::Display {
            self.header(d);
        } else {
            d.brand(LANGUAGE[self.language]);
        }
        let display = self.t("Display", "Экран", "Экран");
        let heading = match self.screen {
            Screen::Sections => self.t("Sections", "Разделы", "Бөлімдер"),
            Screen::ShelfMenu => self.t("Settings", "Настройки", "Баптаулар"),
            Screen::Controls => self.t("Buttons", "Кнопки", "Түймелер"),
            Screen::Display => display,
            _ => self.menu_title(),
        };
        d.text(20, 112, TITLE, heading, false);
        let section = |action| match action {
            Action::Games => self.t("Games", "Игры", "Ойындар"),
            Action::Library => self.t("All books", "Все книги", "Барлық кітап"),
            Action::Settings => self.t("Settings", "Настройки", "Баптаулар"),
            _ => self.t("Refresh", "Обновить", "Жаңарту"),
        };
        let direction = |mask| {
            if self.bindings & mask == 0 {
                self.t("Normal", "Обычно", "Қалыпты")
            } else {
                self.t("Reversed", "Наоборот", "Кері")
            }
        };
        for i in 0..self.menu().len() {
            let action = self.action(i);
            let focused = i == self.option;
            let (label, value) = match action {
                Action::Games | Action::Library | Action::Settings => (section(action), "›"),
                Action::Theme => (
                    self.t("Home", "Главная", "Басты бет"),
                    match self.theme {
                        Theme::Reading => self.t("Now reading", "Сейчас читаю", "Оқып жатырмын"),
                        Theme::Shelf => self.t("Shelf", "Полка", "Сөре"),
                        Theme::Classic => self.t("Classic", "Классика", "Классика"),
                    },
                ),
                Action::Cover => (
                    self.t("Cover", "Обложка", "Мұқаба"),
                    if self.cover {
                        self.t("On", "Вкл.", "Қосулы")
                    } else {
                        self.t("Off", "Выкл.", "Өшірулі")
                    },
                ),
                Action::TitleLength => (
                    self.t("Titles", "Названия", "Атаулар"),
                    if self.long_titles {
                        self.t("Detailed", "Подробно", "Толық")
                    } else {
                        self.t("Compact", "Кратко", "Қысқа")
                    },
                ),
                Action::Controls => (self.t("Buttons", "Кнопки", "Түймелер"), "›"),
                Action::Display => (display, "›"),
                Action::RefreshInterval => (
                    self.t("Full refresh", "Очистка", "Тазарту"),
                    match REFRESH_INTERVALS[self.interval] {
                        5 => self.t("Every 5 frames", "Каждые 5 кадров", "Әр 5 кадр"),
                        10 => self.t("Every 10 frames", "Каждые 10 кадров", "Әр 10 кадр"),
                        15 => self.t("Every 15 frames", "Каждые 15 кадров", "Әр 15 кадр"),
                        _ => self.t("Every time", "Каждый раз", "Әр жолы"),
                    },
                ),
                Action::Indicator => (
                    self.t("Indicator", "Индикатор", "Индикатор"),
                    match self.indicator {
                        Indicator::Voltage => self.t("Voltage", "Напряжение", "Кернеу"),
                        Indicator::Language => self.t("Language", "Язык", "Тіл"),
                        Indicator::Hidden => self.t("Hidden", "Скрыт", "Жасырын"),
                    },
                ),
                Action::ClearScreen => (
                    self.t("Refresh now", "Очистить экран", "Экранды тазарту"),
                    "",
                ),
                Action::Priority => (
                    self.t("First section", "Первый пункт", "Бірінші бөлім"),
                    section(SECTIONS[self.priority]),
                ),
                Action::SwapGroups => (
                    self.t("Select row", "Выбор строки", "Жол таңдау"),
                    if self.bindings & 1 == 0 {
                        self.t("Arrows", "Стрелки", "Көрсеткілер")
                    } else {
                        self.t("Side keys", "Боковые", "Бүйірдегі")
                    },
                ),
                Action::FrontDirection => {
                    (self.t("Arrows", "Стрелки", "Көрсеткілер"), direction(2))
                }
                Action::SideDirection => {
                    (self.t("Side keys", "Боковые", "Бүйірдегі"), direction(4))
                }
                Action::ConfirmKey => (self.t("Confirm", "Подтвердить", "Растау"), self.ok()),
                Action::ResetKeys => (
                    self.t(
                        "Reset buttons",
                        "Сбросить кнопки",
                        "Түймелерді қалпына келтіру",
                    ),
                    "",
                ),
                Action::Size => (
                    self.t("Text size", "Размер текста", "Мәтін өлшемі"),
                    ["20 px", "24 px", "30 px"][self.size],
                ),
                Action::Language => (self.t("Language", "Язык", "Тіл"), LANGUAGE[self.language]),
                Action::Refresh => (
                    self.t(
                        "Refresh library",
                        "Обновить библиотеку",
                        "Кітапхананы жаңарту",
                    ),
                    "",
                ),
                Action::Bookmark => {
                    let label = match self.books.bookmark() {
                        Some(pos) if pos == self.page.start => {
                            self.t("Remove bookmark", "Убрать закладку", "Бетбелгіні жою")
                        }
                        Some(_) => self.t(
                            "Move bookmark here",
                            "Перенести закладку сюда",
                            "Бетбелгіні осында көшіру",
                        ),
                        None => self.t("Add bookmark", "Поставить закладку", "Бетбелгі қосу"),
                    };
                    (label, "")
                }
                Action::GoTo => (
                    self.t("Go to bookmark", "Перейти к закладке", "Бетбелгіге өту"),
                    "",
                ),
                Action::Beginning => (
                    self.t("Start of book", "В начало книги", "Кітаптың басына өту"),
                    "",
                ),
                Action::Shelf => (self.library(), ""),
            };
            let pitch = match self.screen {
                Screen::ShelfMenu => 58,
                Screen::BookMenu => 64,
                _ => 68,
            };
            let y = 126 + i * pitch;
            let baseline = y + pitch / 2 + 8;
            if focused {
                d.focus(y + 2, pitch - 4);
            } else if i + 1 != self.option {
                d.rule(y + pitch - 1);
            }
            d.clipped(
                34,
                baseline,
                UI,
                label,
                399usize.saturating_sub(UI.width(value)),
                false,
            );
            d.right(447, baseline, UI, value, false);
        }
        if self.settings_failed {
            d.center(675, CAPTION, self.failed());
        } else if self.screen == Screen::Controls {
            d.center(
                572,
                CAPTION,
                self.t(
                    "Power resets all buttons.",
                    "Кнопка питания сбросит раскладку.",
                    "Қуат түймесі баптауды қалпына келтіреді.",
                ),
            );
        } else if self.screen == Screen::Display {
            d.center(
                420,
                CAPTION,
                self.t(
                    "Full refresh clears faint traces.",
                    "Очистка убирает следы текста.",
                    "Тазарту мәтін іздерін кетіреді.",
                ),
            );
            d.center(
                454,
                CAPTION,
                self.t(
                    "Longer intervals reduce flashing.",
                    "Чем реже очистка, тем меньше вспышек.",
                    "Аралық ұзарса, экран сирек жыпылықтайды.",
                ),
            );
        } else if self.screen == Screen::BookMenu {
            d.center(
                598,
                CAPTION,
                self.t("Text preview", "Образец текста", "Мәтін үлгісі"),
            );
            d.center(
                638,
                BODY[self.size],
                self.t("A quiet morning", "Тихое утро", "Арайлы таң"),
            );
        }
        if !self.settings_failed {
            self.side_hint(d);
        }
        let ok = if matches!(
            self.action(self.option),
            Action::Size
                | Action::Language
                | Action::Theme
                | Action::Cover
                | Action::TitleLength
                | Action::Indicator
                | Action::RefreshInterval
                | Action::SwapGroups
                | Action::FrontDirection
                | Action::SideDirection
                | Action::ConfirmKey
                | Action::Priority
        ) {
            self.t("Change", "Изменить", "Өзгерту")
        } else {
            self.t("Select", "Выбор", "Таңдау")
        };
        self.menu_hints(d, ok, self.t("Close", "Закрыть", "Жабу"));
    }
}

impl Canvas<'_> {
    fn action_icon(&mut self, action: Action, y: usize) {
        match action {
            Action::Games => {
                self.rect(36, y - 14, 28, 28, false);
                self.rect(38, y - 12, 24, 24, true);
                for (x, dy) in [(42, 6), (54, 6), (42, 18), (54, 18), (48, 12)] {
                    self.rect(x, y - 14 + dy, 4, 4, false);
                }
            }
            Action::Settings => {
                for (dy, x) in [(0, 45), (9, 55), (18, 45)] {
                    self.rect(36, y - 10 + dy, 28, 2, false);
                    self.rect(x - 3, y - 13 + dy, 6, 8, false);
                }
            }
            Action::Refresh => {
                for i in 0..=13usize {
                    let a = (((13 * 13 - i * i) as u32).isqrt()) as usize;
                    for b in [i, a] {
                        let c = if b == i { a } else { i };
                        self.rect(49 - b, y - 1 - c, 3, 3, false);
                        self.rect(49 + b, y - 1 + c, 3, 3, false);
                        if b < 10 || c > 9 {
                            self.rect(49 + b, y - 1 - c, 3, 3, false);
                            self.rect(49 - b, y - 1 + c, 3, 3, false);
                        }
                    }
                }
                for (x, top) in [(60, y - 9), (39, y + 7)] {
                    self.rect(x - 4, top, 10, 3, false);
                    self.rect(
                        if x == 60 { x + 3 } else { x - 4 },
                        if x == 60 { top - 7 } else { top },
                        3,
                        10,
                        false,
                    );
                }
            }
            _ => self.text(34, y + 8, UI, "Aa", false),
        }
    }

    fn front_key(&mut self, cx: usize, key: u8, back: &str) {
        self.rect(cx - 44, 710, 88, 40, false);
        self.rect(cx - 42, 712, 84, 36, true);
        if key == 5 || key == 6 {
            let label = if key == 5 { "OK" } else { back };
            self.text(cx - UI.width(label) / 2, 738, UI, label, false);
        } else {
            self.rect(cx - 13, 729, 27, 3, false);
            for i in 0..10 {
                let x = if key == 1 { cx - 14 + i } else { cx + 11 - i };
                self.rect(x, 729 - i, 3, 3, false);
                self.rect(x, 729 + i, 3, 3, false);
            }
        }
    }

    pub(super) fn hint(&mut self, x: usize, key: &str, action: &str) {
        let width = CAPTION.width(key) + 16;
        self.rect(x, 758, width, 29, false);
        self.rect(x + 1, 759, width - 2, 27, true);
        self.text(x + 8, 779, CAPTION, key, false);
        self.text(x + width + 9, 779, CAPTION, action, false);
    }
}

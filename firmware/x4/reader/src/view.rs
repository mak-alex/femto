use crate::graphics::{BODY, CAPTION, Canvas, Frame, TITLE, UI};
use crate::{
    AUTO_REFRESH, Action, EMPTY_ACTIONS, Indicator, LANGUAGE, REFRESH_INTERVALS, Reader, SECTIONS,
    Screen, Theme,
};

pub(super) enum Arrows {
    Rows,
    Pages,
    Inactive,
}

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
    fn failed(&self) -> &'static str {
        self.t(
            "Not saved • Check SD",
            "Не сохранено • Проверьте SD",
            "Сақталмады • SD картасын тексеріңіз",
        )
    }

    pub(super) fn power_screen(&self, frame: &mut Frame, poweroff: bool) {
        let mut d = Canvas(frame);
        if poweroff {
            d.clear();
            d.brand("Xteink X4");
            d.disc(240, 306, 43, false);
            d.disc(240, 306, 36, true);
            d.rect(224, 262, 33, 16, true);
            d.rect(236, 252, 9, 53, false);
            d.center(
                413,
                TITLE,
                self.t("Powered off", "Устройство выключено", "Құрылғы өшірулі"),
            );
            d.center(
                476,
                UI,
                self.t(
                    "Hold the power button until",
                    "Удерживайте кнопку питания,",
                    "Экран жаңара бастағанша",
                ),
            );
            d.center(
                511,
                UI,
                self.t(
                    "the screen starts to refresh.",
                    "пока экран не начнёт обновляться.",
                    "қуат түймесін басып тұрыңыз.",
                ),
            );
            if self.progress_failed || self.settings_failed || self.game_failed {
                d.rule(713);
                d.center(758, CAPTION, self.failed());
            }
        } else {
            // Preserve the book and every line of text. Replace only the
            // button strip and (in menus) the inactive side-key hints.
            let top = match self.screen {
                Screen::Reading => 732,
                Screen::Home | Screen::Shelf if self.count() != 0 => 732,
                _ => 700,
            };
            d.rect(0, top, 480, 800 - top, true);
            d.rect(20, 733, 440, 2, false);
            let title = self.t("Sleep mode", "Спящий режим", "Ұйқы режимі");
            let x = (480 - TITLE.width(title) - 38) / 2;
            d.disc(x + 13, 754, 13, false);
            d.disc(x + 20, 749, 12, true);
            d.text(x + 38, 765, TITLE, title, false);
            d.center(
                790,
                CAPTION,
                self.t(
                    "Press the power button to wake.",
                    "Чтобы продолжить, нажмите кнопку питания.",
                    "Ояту үшін қуат түймесін басыңыз.",
                ),
            );
        }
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
                if self.game_failed {
                    d.rect(0, 697, 480, 43, true);
                    d.center(725, CAPTION, self.failed());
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
                        "Check format and file integrity.",
                        "Проверьте формат и целостность.",
                        "Пішім мен файлды тексеріңіз.",
                    ),
                );
                d.center(
                    421,
                    CAPTION,
                    self.t(
                        "Check free space on the SD card.",
                        "Проверьте свободное место на SD.",
                        "SD картасындағы бос орынды тексеріңіз.",
                    ),
                );
                d.footer(
                    self.language,
                    self.bindings,
                    self.t("Close", "Закрыть", "Жабу"),
                    self.t("Back", "Назад", "Артқа"),
                    Arrows::Inactive,
                );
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
        } else {
            if unsupported > 0 {
                d.text(
                    22,
                    122,
                    TITLE,
                    self.t("On the card", "На карте", "Картада"),
                    false,
                );
                d.right(458, 122, UI, "XTC", false);
                let mut digits = [0; 4];
                d.right(
                    448 - UI.width("XTC"),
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
            let line = if unsupported > 0 {
                self.t(
                    "XTC is not supported.",
                    "XTC не поддерживается.",
                    "XTC пішіміне қолдау жоқ.",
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
                "EPUB   •   FB2   •   FB2.ZIP   •   OPUB   •   TXT",
                false,
            );
            d.text(22, 248, UI, "/folioink/books/", false);
        }

        for (i, &action) in EMPTY_ACTIONS.iter().enumerate() {
            let y = 316 + 97 * i;
            if i == self.empty_row {
                d.focus(y + 2, 83);
            } else if i + 1 != self.empty_row {
                d.rule(y + 86);
            }
            let (label, value) = match action {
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
                    "Text size, buttons and display",
                    "Размер текста, кнопки и экран",
                    "Мәтін өлшемі, түймелер және экран",
                ),
            );
        } else if self.checked_card {
            d.center(
                666,
                CAPTION,
                if self.scanned {
                    self.t(
                        "Checked • No readable books",
                        "Проверено • Книг нет",
                        "Тексерілді • Кітап жоқ",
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
        let back = if self.screen == Screen::Home {
            self.t("Sections", "Разделы", "Бөлімдер")
        } else {
            self.t("Back", "Назад", "Артқа")
        };
        self.menu_hints(d, back);
    }

    fn side_hint(&self, d: &mut Canvas<'_>) {
        d.center(
            725,
            CAPTION,
            self.t(
                "The side keys also move the focus.",
                "Боковые кнопки тоже двигают рамку.",
                "Бүйір түймелері де жақтауды жылжытады.",
            ),
        );
    }

    fn menu_hints(&self, d: &mut Canvas<'_>, back: &str) {
        d.footer(
            self.language,
            self.bindings,
            self.t("Select", "Выбрать", "Таңдау"),
            back,
            Arrows::Rows,
        );
    }

    fn reading(&self, d: &mut Canvas<'_>) {
        let marked = self
            .books
            .bookmark()
            .is_some_and(|p| p >= self.page.start && p < self.page.next);
        let percent = self.books.percent(self.page.start, self.page.next) as usize;
        if self.progress_failed {
            d.center(33, CAPTION, self.failed());
        } else {
            d.clipped(
                24,
                33,
                CAPTION,
                self.books.title(self.selected),
                if marked { 320 } else { 362 },
                false,
            );
            if marked {
                d.bookmark(357, 11);
            }
            d.number(435, 33, percent, false);
            d.text(441, 33, CAPTION, "%", false);
        }
        d.rule(48);
        self.page.draw(d, self.size);
        d.footer(
            self.language,
            self.bindings,
            self.menu_title(),
            self.t("Back", "Назад", "Артқа"),
            Arrows::Pages,
        );
        d.rule(735);
        d.rect(20, 733, 440 * percent / 100, 5, false);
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
                        AUTO_REFRESH => self.t("Auto", "Авто", "Авто"),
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
                Action::RefreshSpeed => (
                    self.t("Speed", "Скорость", "Жылдамдық"),
                    if self.fast_mode {
                        self.t("Fast", "Быстрая", "Жылдам")
                    } else {
                        self.t("Normal", "Обычная", "Қалыпты")
                    },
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
        if self.screen == Screen::Controls {
            d.center(
                535,
                CAPTION,
                self.t(
                    "Press Power to sleep or wake.",
                    "Кнопка питания усыпляет и будит X4.",
                    "Ұйықтату не ояту үшін қуат түймесін басыңыз.",
                ),
            );
            d.center(
                571,
                CAPTION,
                self.t(
                    "Hold for 1.5 s and release to turn off.",
                    "Для выключения зажмите на 1,5 с и отпустите.",
                    "Өшіру үшін 1,5 с басып тұрып, жіберіңіз.",
                ),
            );
        } else if self.screen == Screen::Display {
            if REFRESH_INTERVALS[self.interval] == AUTO_REFRESH {
                d.center(
                    454,
                    CAPTION,
                    self.t(
                        "Auto clears on the 10th change in one area",
                        "Автоочистка при 10-й смене одного участка",
                        "Бір аймақ 10 рет өзгергенде немесе",
                    ),
                );
                d.center(
                    488,
                    CAPTION,
                    self.t(
                        "or after 15 partial updates.",
                        "или после 15 частичных обновлений.",
                        "15 ішінара жаңартудан кейін тазаланады.",
                    ),
                );
            } else {
                d.center(
                    454,
                    CAPTION,
                    self.t(
                        "Longer intervals reduce flashing.",
                        "Чем реже очистка, тем меньше вспышек.",
                        "Аралық ұзарса, экран сирек жыпылықтайды.",
                    ),
                );
            }
            d.center(
                552,
                CAPTION,
                self.t(
                    "Fast is for repeated presses in menus.",
                    "Быстрый режим для серии нажатий в меню.",
                    "«Жылдам» мәзірде қатар басуға арналған.",
                ),
            );
            d.center(
                586,
                CAPTION,
                self.t(
                    "Faint traces of text may remain.",
                    "Могут остаться следы текста.",
                    "Мәтін іздері қалуы мүмкін.",
                ),
            );
            d.center(
                620,
                CAPTION,
                self.t(
                    "Choose “Refresh now” to clear them.",
                    "Чтобы убрать их, выберите «Очистить экран».",
                    "Кетіргіңіз келсе, «Экранды тазарту» таңдаңыз.",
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
        // Missing cards prevent persistence, but the current session still
        // uses the selected speed and needs the warning about ghosting.
        if self.settings_failed {
            d.center(675, CAPTION, self.failed());
        } else {
            self.side_hint(d);
        }
        self.menu_hints(d, self.t("Back", "Назад", "Артқа"));
    }
}

impl Canvas<'_> {
    fn disc(&mut self, x: usize, y: usize, radius: usize, white: bool) {
        for row in y - radius..=y + radius {
            let dy = row.abs_diff(y);
            let dx = (radius * radius - dy * dy).isqrt();
            self.rect(x - dx, row, 2 * dx + 1, 1, white);
        }
    }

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

    // The two pairs are aligned with the physical switches. Only the
    // actions move when OK/Back or the front direction is reversed.
    pub(super) fn footer(
        &mut self,
        language: usize,
        bindings: u8,
        select: &str,
        back: &str,
        arrows: Arrows,
    ) {
        let (up, down) = match arrows {
            Arrows::Rows => (
                ["Up", "Вверх", "Жоғары"][language],
                ["Down", "Вниз", "Төмен"][language],
            ),
            Arrows::Pages => (
                ["Prev.", "Пред.", "Алд."][language],
                ["Next", "След.", "Кел."][language],
            ),
            Arrows::Inactive => ("", ""),
        };
        let mut labels = [select, back, up, down];
        if bindings & 8 != 0 {
            labels.swap(0, 1);
        }
        if bindings & 2 != 0 {
            labels.swap(2, 3);
        }
        const WIDTH: usize = 102;
        for (x, label) in [10, 120, 258, 368].into_iter().zip(labels) {
            let y = if label.is_empty() { 788 } else { 754 };
            // Two-pixel outline with rounded shoulders, open at the bezel.
            const INSETS: [usize; 9] = [7, 5, 3, 2, 2, 1, 1, 0, 0];
            for (dy, inset) in INSETS.into_iter().enumerate() {
                if dy < 2 {
                    self.rect(x + inset, y + dy, WIDTH - 2 * inset, 1, false);
                } else {
                    let outer = INSETS[dy - 2].min(5) + 2;
                    self.rect(x + inset, y + dy, outer - inset, 1, false);
                    self.rect(x + WIDTH - outer, y + dy, outer - inset, 1, false);
                }
            }
            for side in [x, x + WIDTH - 2] {
                self.rect(side, y + 9, 2, 800 - y - 9, false);
            }
            if !label.is_empty() {
                // A second strike darkens the 1-bit glyph. Advance each
                // extra pixel too, so neighbouring stems stay separate.
                let width = CAPTION.width(label) + label.chars().count();
                debug_assert!(width <= WIDTH - 10, "{label}");
                let mut left = x + (WIDTH - width) / 2;
                for ch in label.chars() {
                    let mut bytes = [0; 4];
                    let glyph = ch.encode_utf8(&mut bytes);
                    self.text(left, 783, CAPTION, glyph, false);
                    self.text(left + 1, 783, CAPTION, glyph, false);
                    left += CAPTION.advance(ch) + 1;
                }
            }
        }
    }
}

use crate::graphics::{BODY, CAPTION, Canvas, Frame, TITLE, UI};
use crate::{Action, LANGUAGE, Reader, SECTIONS, Screen, Theme};

impl Reader {
    pub(super) fn t(&self, en: &'static str, ru: &'static str, kk: &'static str) -> &'static str {
        [en, ru, kk][self.language]
    }
    fn library(&self) -> &'static str {
        self.t("Library", "Библиотека", "Кітапхана")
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
            Screen::ShelfMenu | Screen::BookMenu | Screen::Sections | Screen::Controls => {
                self.options(&mut d)
            }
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

    fn shelf(&self, d: &mut Canvas<'_>) {
        d.brand(if self.battery == 0 {
            LANGUAGE[self.language]
        } else {
            ""
        });
        if self.battery > 0 {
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
        if self.screen == Screen::Home && self.theme == Theme::Reading && self.count() > 0 {
            self.reading_home(d);
            return;
        }
        d.text(20, 108, TITLE, self.library(), false);
        if self.count() == 0 {
            if self.scanned {
                d.center(
                    305,
                    TITLE,
                    self.t("No books yet", "Здесь пока пусто", "Кітаптар жоқ"),
                );
                d.center(
                    353,
                    UI,
                    self.t(
                        "Add UTF-8 TXT or FB2 files to",
                        "Добавьте TXT или FB2 в UTF-8",
                        "UTF-8 TXT немесе FB2 қосыңыз",
                    ),
                );
                d.center(404, TITLE, "/folioink/books/");
                d.rule(736);
                d.hint(20, self.ok(), self.t("Refresh", "Обновить", "Жаңарту"));
            } else {
                d.center(
                    315,
                    TITLE,
                    self.t(
                        "SD card unavailable",
                        "Карта SD недоступна",
                        "SD картасы қолжетімсіз",
                    ),
                );
                d.center(
                    366,
                    UI,
                    self.t(
                        "Power off the X4.",
                        "Выключите X4.",
                        "X4 құрылғысын өшіріңіз.",
                    ),
                );
                d.center(
                    402,
                    UI,
                    self.t(
                        "Check the card and restart.",
                        "Проверьте карту и включите X4.",
                        "Картаны тексеріп, қайта қосыңыз.",
                    ),
                );
                d.rule(736);
            }
        } else {
            self.list(d);
            return;
        }
        if self.screen == Screen::Home {
            d.rule(503);
            d.text(31, 557, UI, self.back(), false);
            d.right(
                448,
                557,
                UI,
                self.t("Sections › Games", "Разделы › Игры", "Бөлімдер › Ойындар"),
                false,
            );
            d.text(31, 614, UI, self.t("Power", "Питание", "Қуат"), false);
            d.right(
                448,
                614,
                UI,
                self.t("Settings", "Настройки", "Баптаулар"),
                false,
            );
            d.hint(245, self.back(), self.t("Sections", "Разделы", "Бөлімдер"));
        } else {
            d.hint(245, self.back(), self.t("Return", "Вернуться", "Оралу"));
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
        d.brand(LANGUAGE[self.language]);
        let heading = match self.screen {
            Screen::Sections => self.t("Sections", "Разделы", "Бөлімдер"),
            Screen::ShelfMenu => self.t("Settings", "Настройки", "Баптаулар"),
            Screen::Controls => self.t("Buttons", "Кнопки", "Түймелер"),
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
            let y = 136 + i * 72;
            if focused {
                d.focus(y + 2, 68);
            } else if i + 1 != self.option {
                d.rule(y + 71);
            }
            d.clipped(
                34,
                y + 44,
                UI,
                label,
                399usize.saturating_sub(UI.width(value)),
                false,
            );
            d.right(447, y + 44, UI, value, false);
        }
        if self.settings_failed {
            d.center(730, CAPTION, self.failed());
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
        } else if self.screen == Screen::BookMenu {
            d.center(
                615,
                CAPTION,
                self.t("Text preview", "Образец текста", "Мәтін үлгісі"),
            );
            d.center(
                667,
                BODY[self.size],
                self.t("A quiet morning", "Тихое утро", "Арайлы таң"),
            );
        }
        d.rule(736);
        let ok = if matches!(
            self.action(self.option),
            Action::Size
                | Action::Language
                | Action::Theme
                | Action::Cover
                | Action::TitleLength
                | Action::SwapGroups
                | Action::FrontDirection
                | Action::SideDirection
                | Action::ConfirmKey
                | Action::Priority
        ) {
            self.t("Change", "Изменить", "Өзгерту")
        } else {
            self.t("Select", "Выбрать", "Таңдау")
        };
        d.hint(20, self.ok(), ok);
        d.hint(258, self.back(), self.t("Close", "Закрыть", "Жабу"));
    }
}

impl Canvas<'_> {
    pub(super) fn hint(&mut self, x: usize, key: &str, action: &str) {
        let width = CAPTION.width(key) + 16;
        self.rect(x, 758, width, 29, false);
        self.rect(x + 1, 759, width - 2, 27, true);
        self.text(x + 8, 779, CAPTION, key, false);
        self.text(x + width + 9, 779, CAPTION, action, false);
    }
}

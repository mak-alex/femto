use crate::graphics::{BODY, CAPTION, Canvas, Frame, TITLE, UI};
use crate::pages::line;
use crate::{Action, LANGUAGE, PER_SCREEN, Reader, Screen};

impl Reader {
    fn t(&self, en: &'static str, ru: &'static str, kk: &'static str) -> &'static str {
        [en, ru, kk][self.language]
    }
    fn library(&self) -> &'static str {
        self.t("Library", "Библиотека", "Кітапхана")
    }
    fn menu_title(&self) -> &'static str {
        self.t("Menu", "Меню", "Мәзір")
    }
    fn ok(&self) -> &'static str {
        self.t("OK", "ОК", "ОК")
    }
    fn back(&self) -> &'static str {
        self.t("Back", "Назад", "Артқа")
    }
    fn failed(&self) -> &'static str {
        self.t(
            "Not saved • Check SD",
            "Не сохранено • Проверьте SD",
            "Сақталмады • SD картасын тексеріңіз",
        )
    }

    pub(super) fn render(&self, frame: &mut Frame) {
        let mut d = Canvas(frame);
        d.clear();
        match self.screen {
            Screen::Reading => self.reading(&mut d),
            Screen::Shelf => self.shelf(&mut d),
            Screen::ShelfMenu | Screen::BookMenu => self.options(&mut d),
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

    fn render_count(&self, d: &mut Canvas<'_>) {
        let slash = if self.count() < 10 { 432 } else { 421 };
        d.number(slash - 8, 104, self.selected + 1, false);
        d.text(slash, 104, CAPTION, "/", false);
        d.number(458, 104, self.count(), false);
    }

    fn shelf(&self, d: &mut Canvas<'_>) {
        d.brand(LANGUAGE[self.language]);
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
            self.render_count(d);
            let first = self.selected / PER_SCREEN * PER_SCREEN;
            for i in first..(first + PER_SCREEN).min(self.count()) {
                let y = 127 + 86 * (i - first);
                let selected = self.selected == i;
                if selected {
                    d.focus(y + 2, 82);
                } else if i + 1 != self.selected {
                    d.rule(y + 85);
                }
                d.number(50, y + 49, i + 1, false);
                let title = self.books.title(i);
                let (first_line, used) = line(title, UI, 366);
                let rest = title[used..].trim_start();
                if rest.is_empty() {
                    d.text(68, y + 51, UI, first_line, false);
                } else {
                    d.text(68, y + 36, UI, first_line, false);
                    d.clipped(68, y + 65, UI, rest, 366, false);
                }
                if selected {
                    d.text(441, y + 50, UI, "›", false);
                }
            }
            d.hint(20, self.ok(), self.t("Read", "Читать", "Оқу"));
        }
        d.hint(258, self.back(), self.menu_title());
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
        d.text(20, 112, TITLE, self.menu_title(), false);
        for (i, &action) in self.menu().iter().enumerate() {
            let focused = i == self.option;
            let (label, value) = match action {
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
            d.text(34, y + 44, UI, label, false);
            d.right(447, y + 44, UI, value, false);
        }
        if self.settings_failed {
            d.center(637, CAPTION, self.failed());
        } else {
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
        let ok = if matches!(self.menu()[self.option], Action::Size | Action::Language) {
            self.t("Change", "Изменить", "Өзгерту")
        } else {
            self.t("Select", "Выбрать", "Таңдау")
        };
        d.hint(20, self.ok(), ok);
        d.hint(258, self.back(), self.t("Close", "Закрыть", "Жабу"));
    }
}

impl Canvas<'_> {
    fn hint(&mut self, x: usize, key: &str, action: &str) {
        let width = CAPTION.width(key) + 16;
        self.rect(x, 758, width, 29, false);
        self.rect(x + 1, 759, width - 2, 27, true);
        self.text(x + 8, 779, CAPTION, key, false);
        self.text(x + width + 9, 779, CAPTION, action, false);
    }
}

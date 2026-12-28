//! The X4 home is a single column. Only real file names or the explicit
//! “Author — Title” convention supply book metadata. A sidecar can replace the ornament.
use crate::graphics::{BODY, CAPTION, Canvas, Font, TITLE, UI};
use crate::pages::line;
use crate::{PER_SCREEN, Reader, Screen};

impl Reader {
    pub(super) fn cache_cover(&mut self) {
        if !self.cover
            || self.screen != Screen::Home
            || self.count() == 0
            || self.theme == crate::Theme::Classic
            || (self.compact() && self.shelf_row() >= PER_SCREEN)
        {
            return;
        }
        let book = self.current();
        let id = self.books.file_key(book);
        if self.cover_id != Some(id) {
            self.cover_present = self.books.cover(book, &mut self.cover_data).is_some();
            self.cover_id = Some(id);
        }
    }

    fn draw_cover(&self, d: &mut Canvas<'_>, x: usize, y: usize, w: usize, h: usize) {
        if !self.cover_present {
            d.cover(x, y, w, h);
            return;
        }
        for dy in 0..h {
            let row = dy * 96 / h;
            for dx in 0..w {
                let col = dx * 64 / w;
                if self.cover_data[8 * row + col / 8] & (0x80 >> (col % 8)) != 0 {
                    d.rect(x + dx, y + dy, 1, 1, false);
                }
            }
        }
    }

    fn details(&self, book: usize) -> (&str, &str) {
        let title = self.books.title(book);
        if let Some((author, name)) = title.split_once(" — ")
            && !name.trim().is_empty()
            && !author.trim().is_empty()
        {
            (name.trim(), author.trim())
        } else {
            (title, self.books.format(book))
        }
    }

    fn percentage(&self, d: &mut Canvas<'_>, x: usize, y: usize, percent: u8) {
        d.number(x - 18, y, percent as usize, false);
        d.text(x - 16, y, CAPTION, "%", false);
    }

    fn current_progress(&self, d: &mut Canvas<'_>, x: usize, y: usize) {
        if self.recent[0].id == 0 {
            d.text(
                x,
                y + 9,
                CAPTION,
                self.t("Ready to start", "Начать чтение", "Оқуды бастау"),
                false,
            );
            return;
        }
        let percent = self.recent[0].percent;
        let width = 370 - x;
        d.rect(x, y, width, 12, false);
        d.rect(x + 2, y + 2, width - 4, 8, true);
        d.rect(x, y, percent as usize * width / 100, 12, false);
        self.percentage(d, 444, y + 12, percent);
    }

    pub(super) fn reading_home(&self, d: &mut Canvas<'_>) {
        let (title, author) = self.details(self.current());
        if self.home_row == 0 {
            d.focus(86, 313);
        } else {
            d.rule(398);
        }
        let (cx, width) = if self.cover {
            self.draw_cover(d, 33, 119, 128, 192);
            (308, 270)
        } else {
            (240, 402)
        };
        let (_, first) = line(title, BODY[2], width);
        let fits = BODY[2].width(title[first..].trim_start()) <= width;
        let (font, limit, step) = match (self.cover, self.long_titles && !fits) {
            (true, true) => (BODY[0], 6, 27),
            (false, true) => (BODY[1], 5, 33),
            (_, false) => (BODY[2], 2, 41),
        };
        if limit == 2 && self.recent[0].id != 0 {
            d.centered(
                cx,
                135,
                CAPTION,
                self.t("NOW READING", "СЕЙЧАС ЧИТАЮ", "ОҚЫП ЖАТЫРМЫН"),
                width,
            );
        }
        let mut lines = [""; 6];
        let mut count = 0;
        let mut rest = title;
        while count < limit && !rest.is_empty() {
            let (next, used) = line(rest, font, width);
            lines[count] = if count + 1 == limit { rest } else { next };
            rest = rest[used..].trim_start();
            count += 1;
        }
        let top = if limit == 2 { 214 } else { 197 } - step * count.saturating_sub(1) / 2;
        for (i, text) in lines[..count].iter().enumerate() {
            d.centered(cx, top + i * step, font, text, width);
        }
        d.ornament(cx, 289);
        d.centered(cx, 326, UI, author, width);
        self.current_progress(d, 36, 355);
        d.text(
            20,
            443,
            TITLE,
            self.t("Recent", "Недавние", "Соңғылар"),
            false,
        );
        if self.home_books() == 1 {
            d.center(
                538,
                CAPTION,
                self.t(
                    "Other books you open will appear here.",
                    "Здесь появятся другие открытые книги.",
                    "Мұнда басқа ашылған кітаптар көрінеді.",
                ),
            );
        }
        for row in 1..self.home_books() {
            let y = 458 + (row - 1) * 92;
            if self.home_row == row {
                d.focus(y + 2, 88);
            }
            let recent = self.recent[row];
            let Some(book) = self.find(recent.id) else {
                continue;
            };
            let (name, writer) = self.details(book);
            d.clipped(36, y + 42, UI, name, 335, false);
            d.clipped(36, y + 69, CAPTION, writer, 335, false);
            self.percentage(d, 444, y + 52, recent.percent);
            d.rule(y + 92);
        }
        let all = self.home_row == self.home_books();
        if all {
            d.focus(644, 84);
        }
        d.books_icon(36, 672);
        d.text(
            83,
            694,
            UI,
            if self.books.truncated() {
                self.partial_list()
            } else {
                self.t("All books", "Все книги", "Барлық кітап")
            },
            false,
        );
        d.number(413, 693, self.count(), false);
        d.text(434, 693, UI, "›", false);
        self.home_hints(d, all);
    }

    pub(super) fn list(&self, d: &mut Canvas<'_>) {
        let selected = self.shelf_row();
        let page = selected / PER_SCREEN;
        let pages = self.count().div_ceil(PER_SCREEN);
        d.number(337, 104, page + 1, false);
        d.text(344, 104, CAPTION, "/", false);
        d.number(380, 104, pages, false);
        for (x, up, active) in [(408, true, page > 0), (445, false, page + 1 < pages)] {
            for row in 0..12 {
                let y = if up { 92 + row } else { 104 - row };
                let w = 1 + row * 2 / 3;
                d.rect(x - w, y, w * 2, 1, false);
                if !active && (3..10).contains(&row) {
                    d.rect(x + 2 - w, y, w * 2 - 4, 1, true);
                }
            }
        }
        let first = page * PER_SCREEN;
        let lead = self.compact() && page == 0;
        if lead {
            if selected == 0 {
                d.focus(125, 135);
            }
            let x = if self.cover {
                self.draw_cover(d, 32, 141, 69, 104);
                119
            } else {
                36
            };
            let label = if self.recent[0].id == 0 {
                self.t("First book", "Первая книга", "Бірінші кітап")
            } else {
                self.t("Now reading", "Сейчас читаю", "Оқып жатырмын")
            };
            d.text(x, 153, CAPTION, label, false);
            d.title_lines(
                x,
                194,
                self.details(self.current()).0,
                444 - x,
                self.long_titles,
            );
            self.current_progress(d, x, 226);
            d.rule(261);
        }
        let start = first + usize::from(lead);
        let (top, h) = if lead { (262, 78) } else { (126, 86) };
        for row in start..(first + PER_SCREEN).min(self.count()) {
            let y = top + (row - start) * h;
            let book = self.shelf_index(row);
            let focused = selected == row;
            if focused {
                d.focus(y + 2, h - 4);
            } else if row + 1 != selected {
                d.rule(y + h - 1);
            }
            d.number(51, y + h / 2 + 6, row + 1, false);
            if self.compact() {
                let (name, author) = self.details(book);
                let recent = self
                    .recent
                    .iter()
                    .find(|r| r.id == self.books.file_key(book));
                let width = if recent.is_some() { 304 } else { 371 };
                d.clipped(68, y + h / 2 - 3, UI, name, width, false);
                d.clipped(68, y + h / 2 + 23, CAPTION, author, width, false);
                if let Some(r) = recent {
                    self.percentage(d, 445, y + h / 2 + 6, r.percent);
                }
            } else {
                d.title_lines(68, y + 51, self.books.title(book), 366, self.long_titles);
                if focused {
                    d.text(441, y + 51, UI, "›", false);
                }
            }
        }
        self.home_hints(d, false);
    }

    fn home_hints(&self, d: &mut Canvas<'_>, all: bool) {
        d.rule(739);
        let back = if self.screen == Screen::Home {
            self.t("Sections", "Разделы", "Бөлімдер")
        } else {
            self.t("Return", "Вернуться", "Оралу")
        };
        let ok = if all {
            self.t("Open", "Открыть", "Ашу")
        } else {
            self.t("Read", "Читать", "Оқу")
        };
        d.hint(20, self.back(), back);
        d.hint(195, self.ok(), ok);
        if self.bindings & 1 == 0 {
            d.rect(334, 758, 57, 29, false);
            d.rect(335, 759, 55, 27, true);
            for (x, dir) in [(341, 1), (384, -1)] {
                for i in 0..7isize {
                    let left = (x + i * dir) as usize;
                    d.rect(left, 772 - i as usize, 2, 2, false);
                    d.rect(left, 772 + i as usize, 2, 2, false);
                }
                d.rect(if dir == 1 { 341 } else { 367 }, 772, 18, 2, false);
            }
            d.text(
                397,
                779,
                CAPTION,
                self.t("Select", "Выбор", "Таңдау"),
                false,
            );
        } else {
            d.right(
                461,
                779,
                CAPTION,
                self.t("Side: row", "Сбоку: ряд", "Бүйір: жол"),
                false,
            );
        }
    }
}

impl Canvas<'_> {
    fn centered(&mut self, cx: usize, y: usize, font: Font, text: &str, width: usize) {
        let x = cx - font.width(text).min(width) / 2;
        self.clipped(x, y, font, text, width, false);
    }
    fn ornament(&mut self, cx: usize, y: usize) {
        self.rect(cx - 58, y, 47, 2, false);
        self.rect(cx + 11, y, 47, 2, false);
        for row in 0..11usize {
            let half = 6 - row.abs_diff(5);
            self.rect(cx - half, y + row - 5, half * 2, 1, false);
        }
    }
    fn cover(&mut self, x: usize, y: usize, w: usize, h: usize) {
        self.rect(x, y, w, h, false);
        self.rect(x + 2, y + 2, w - 4, h - 4, true);
        self.rect(x + 7, y, 2, h, false);
        let cx = x + w / 2 + 4;
        let cy = y + h / 2;
        let radius = w / 3;
        for dy in 0..radius {
            let dx = radius - dy;
            for row in [cy + dy, cy - dy] {
                self.rect(cx - dx, row, 2, 1, false);
                self.rect(cx + dx, row, 2, 1, false);
                if dy < radius / 2 {
                    self.rect(cx - dx / 2, row, dx, 1, false);
                }
            }
        }
        for row in [y + 13, y + 17, y + h - 14, y + h - 18] {
            self.rect(x + 15, row, w - 24, 1, false);
        }
    }
    fn title_lines(&mut self, x: usize, center: usize, text: &str, width: usize, long: bool) {
        let (first, used) = line(text, UI, width);
        let rest = text[used..].trim_start();
        if long && !rest.is_empty() {
            self.text(x, center - 14, UI, first, false);
            self.clipped(x, center + 13, UI, rest, width, false);
        } else {
            self.clipped(x, center, UI, text, width, false);
        }
    }
    fn books_icon(&mut self, x: usize, y: usize) {
        for i in 0..2 {
            self.rect(x + i * 10, y, 8, 28, false);
            self.rect(x + i * 10 + 2, y + 2, 4, 24, true);
        }
        for i in 0..25 {
            self.rect(x + 18 + i / 4, y + 2 + i, 8, 1, false);
            if (2..23).contains(&i) {
                self.rect(x + 20 + i / 4, y + 2 + i, 4, 1, true);
            }
        }
    }
}

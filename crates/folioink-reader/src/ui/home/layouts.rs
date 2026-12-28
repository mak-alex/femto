//! Portrait Home uses the already loaded catalogue and saved locators.
//! Only the current document can provide a thumbnail or an accurate percentage.
use super::*;
use crate::{document::TextStyle, state::Library};

const RECENT: usize = 512;
const SHELF: usize = 264;

impl ReaderUi {
    /// Keep at most six indices, with stable library order for timestamp ties.
    /// Some cards contain the same work in more than one folder.
    fn home_books(&self, reader: &Reader, shelf: bool) -> Vec<usize> {
        let limit = if shelf { 6 } else { 2 };
        let entries = &self.library.entries;
        let mut picks: Vec<usize> = Vec::with_capacity(limit);
        let opened = |i: usize| {
            reader
                .state
                .books
                .get(&entries[i].metadata.id)
                .map(|b| b.last_opened)
        };
        for (index, entry) in entries.iter().enumerate() {
            let key = opened(index);
            if (!shelf && key.is_none()) || entry.metadata.id == reader.document.metadata.id {
                continue;
            }
            if picks.len() == limit && opened(picks[limit - 1]) >= key {
                continue;
            }
            if picks
                .iter()
                .any(|&i| entries[i].metadata.id == entry.metadata.id)
            {
                continue;
            }
            let at = picks.partition_point(|&i| opened(i) >= key);
            if picks.len() == limit {
                picks.pop();
            }
            picks.insert(at, index);
        }
        picks
    }

    pub(super) fn reading_home_entries<'a>(&'a self, reader: &Reader, rows: &mut Vec<Entry<'a>>) {
        let shelf = reader.state.home.layout == HomeLayout::Shelf;
        let labels = self.language.labels();
        let empty = self.library.entries.is_empty();
        let (label, cmd) = if empty {
            (labels.all_books, Command::Open(Panel::Books))
        } else {
            (labels.resume, Command::Resume)
        };
        rows.push((
            label,
            cmd,
            Area(0, 76, WIDTH, if shelf { SHELF - 76 } else { 372 }),
        ));
        if !shelf {
            rows.push((
                labels.recent,
                Command::Open(Panel::Recent),
                Area(0, 448, WIDTH, RECENT - 448),
            ));
        }
        let (y, height) = if shelf { (SHELF, 72) } else { (RECENT, 92) };
        for (row, index) in self.home_books(reader, shelf).into_iter().enumerate() {
            let title = self.library.entries[index].metadata.title.as_str();
            rows.push((
                title,
                Command::Book(index),
                Area(0, y + row * height, WIDTH, height),
            ));
        }
        for (slot, key) in self.home_order(reader)[..2].iter().enumerate() {
            let (title, cmd) = self.home_action(*key);
            rows.push((title, cmd, Area(slot * 160, TOOLS, 160, HEIGHT - TOOLS)));
        }
        rows.push((
            self.home_heading(Panel::HomeMore),
            Command::Open(Panel::HomeMore),
            Area(320, TOOLS, 160, HEIGHT - TOOLS),
        ));
    }
}

/// Reuse the same bounded thumbnail across theme changes, including the small shelf cover.
pub(super) fn cover(canvas: &mut Canvas, reader: &mut Reader, levels: u16) {
    let (x, y, width, height) = match reader.state.home.layout {
        HomeLayout::Classic | HomeLayout::Reading => (34, 106, COVER.0, COVER.1),
        HomeLayout::Shelf => (22, 133, 76, 114),
    };
    let Some(image) = reader.home_cover(COVER.0 as u32, COVER.1 as u32, levels) else {
        if width == COVER.0 {
            canvas.landscape(x, y);
        } else {
            canvas.frame(x, y, width, height, 0);
            canvas.icon(Icon::Read, x + width / 2, y + height / 2, 0);
        }
        return;
    };
    let (src_w, src_h) = (image.size.width as usize, image.size.height as usize);
    if !(8..=COVER.0).contains(&src_w)
        || !(8..=COVER.1).contains(&src_h)
        || image.pixels.len() != src_w * src_h
    {
        return;
    }
    let (w, h) = (src_w * width / COVER.0, src_h * height / COVER.1);
    let (x, y) = (x + (width - w) / 2, y + (height - h) / 2);
    if (w, h) == (src_w, src_h) {
        canvas.blit(x, y, &image.pixels, w, false);
    } else {
        for row in 0..h {
            for col in 0..w {
                canvas.pixels[(y + row) * WIDTH + x + col] =
                    image.pixels[(row * src_h / h) * src_w + col * src_w / w];
            }
        }
    }
    canvas.frame(x, y, w, h, 0);
}

impl Sheet<'_> {
    /// Greedy word wrapping with grapheme-safe truncation at the last visible line.
    /// Measure with the same menu font as the label to preserve Cyrillic and Kazakh.
    pub(super) fn home_title(
        &mut self,
        area: Area,
        size: u32,
        lines: usize,
        center: bool,
    ) -> Result<()> {
        let Area(x, y, w, h) = area;
        let prefs = self.reader.state.home;
        let limit = if prefs.long_title { lines } else { 1 };
        let title = &self.reader.document.metadata.title;
        let bounded: String = title.graphemes(true).take(256).collect();
        let text = bounded.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut rest = text.as_str();
        let mut rows = Vec::with_capacity(limit);
        let style = TextStyle {
            bold: true,
            ..Default::default()
        };
        let fonts = if center {
            &self.reader.fonts
        } else {
            self.reader.fonts.menu(rest, true)
        };
        while !rest.is_empty() && rows.len() < limit {
            let mut part = rest.to_owned();
            fonts.elide_label(&mut part, w as u32, size, style);
            if part == rest || rows.len() + 1 == limit {
                rows.push(part);
                break;
            }
            let prefix = part.trim_end_matches('…');
            if prefix.is_empty() {
                break;
            }
            let cut = prefix.rfind(' ').filter(|&i| i > 0).unwrap_or(prefix.len());
            rows.push(rest[..cut].to_owned());
            rest = rest[cut..].trim_start();
        }
        let line = (size as usize * 5 / 4).min(h / rows.len().max(1));
        let top = y + (h - rows.len() * line) / 2;
        for (n, part) in rows.iter().enumerate() {
            let cell = if center {
                CellStyle::HomeTitle { size }
            } else {
                CellStyle::Label { size, bold: true }
            };
            self.styled_label(part, Area(x, top + n * line, w, line), cell, center)?;
        }
        Ok(())
    }

    pub(super) fn reading_home(
        &mut self,
        library: &Library,
        selected: bool,
        entries: &[Entry<'_>],
    ) -> Result<()> {
        let shelf = self.reader.state.home.layout == HomeLayout::Shelf;
        let empty = library.entries.is_empty();
        let area = if shelf {
            Area(10, 120, 460, 140)
        } else {
            Area(16, 87, 448, 354)
        };
        if !shelf || selected {
            self.canvas.border(area, 15, if selected { 3 } else { 2 });
        }
        if shelf {
            self.label(
                self.language.labels().library,
                Area(22, 78, 270, 40),
                25,
                true,
                false,
            )?;
            let n = library.entries.len();
            let unit = self.local(
                plural(n, ["книга", "книги", "книг"]),
                if n == 1 { "book" } else { "books" },
                "кітап",
            );
            self.label(
                &format!("{n} {unit}"),
                Area(304, 78, 158, 40),
                18,
                false,
                true,
            )?;
            if !selected {
                self.canvas.fill(22, SHELF, 436, 2, 0);
            }
        }
        if empty {
            self.label(
                self.local(
                    "В библиотеке нет книг",
                    "No books in the library",
                    "Кітапхана бос",
                ),
                Area(28, area.1 + 8, 424, area.3 / 2),
                22,
                true,
                true,
            )?;
            self.label(
                self.local(
                    "Скопируйте книги в /folioink/ на карту",
                    "Copy books to /folioink/ on the card",
                    "Кітаптарды картадағы /folioink/ қалтасына көшіріңіз",
                ),
                Area(35, area.1 + area.3 / 2, 410, area.3 / 2 - 12),
                17,
                false,
                true,
            )?;
        } else {
            self.reading_card(shelf)?;
        }
        if !entries
            .iter()
            .any(|(_, cmd, _)| matches!(cmd, Command::Book(_)))
        {
            let top = if shelf { SHELF } else { RECENT };
            self.label(
                self.local(
                    "Здесь появятся другие книги",
                    "Other books will appear here",
                    "Басқа кітаптар осында көрсетіледі",
                ),
                Area(32, top + 18, 416, 72),
                18,
                false,
                true,
            )?;
        }
        self.canvas.fill(18, TOOLS, 444, 2, 0);
        for x in [160, 320] {
            self.canvas.fill(x, 715, 1, 65, 0);
        }
        Ok(())
    }

    fn reading_card(&mut self, shelf: bool) -> Result<()> {
        let prefs = self.reader.state.home;
        let cover = prefs.cover;
        let heading = self.local("СЕЙЧАС ЧИТАЮ", "NOW READING", "ҚАЗІР ОҚЫП ЖАТЫРМЫН");
        let author = &self.reader.document.metadata.author;
        let (x, y, w) = if shelf {
            let left = if cover { 112 } else { 23 };
            self.label(heading, Area(left, 127, 456 - left, 25), 15, true, false)?;
            self.home_title(Area(left, 154, 456 - left, 56), 22, 2, false)?;
            self.label(author, Area(left, 210, 456 - left, 22), 17, false, false)?;
            (left, 238, 380 - left)
        } else {
            let left = if cover { 194 } else { 36 };
            let width = 446 - left;
            self.label(heading, Area(left, 101, width, 29), 14, true, true)?;
            // A short title gets larger type and a small centered ornament.
            let compact = !prefs.long_title
                || self.reader.document.metadata.title.chars().take(35).count() <= 30;
            let (size, lines) = match (compact, cover) {
                (true, true) => (31, 3),
                (true, false) => (37, 3),
                (false, true) => (18, 7),
                (false, false) => (24, 5),
            };
            let h = if compact { 126 } else { 165 };
            self.home_title(Area(left, 132, width, h), size, lines, true)?;
            if compact {
                let mid = left + width / 2;
                for dx in [mid - 53, mid + 10] {
                    self.canvas.fill(dx, 265, 43, 2, 0);
                }
                for dy in 0..11 {
                    let half = 5usize.abs_diff(dy);
                    self.canvas
                        .fill(mid - 5 + half, 260 + dy, 11 - half * 2, 1, 0);
                }
            }
            self.label(
                author,
                Area(left, if compact { 278 } else { 298 }, width, 33),
                18,
                false,
                true,
            )?;
            self.canvas.border(Area(35, 375, 410, 49), 12, 2);
            self.label(
                self.local("Продолжить", "Continue", "Жалғастыру"),
                Area(51, 377, 330, 45),
                22,
                true,
                true,
            )?;
            self.canvas.fill(399, 398, 19, 3, 0);
            self.canvas.chevron(416, 399, true, 0);
            (36, 347, 332)
        };
        let progress = self.reader.book_progress_percent();
        self.canvas.frame(x, y, w, 10, 0);
        if let Some(percent) = progress {
            self.canvas
                .fill(x, y, w * usize::from(percent.min(100)) / 100, 10, 0);
            self.label(
                &progress_label(self.reader, percent),
                Area(383, y - 10, 72, 28),
                20,
                true,
                true,
            )?;
        } else if let Some((bytes, total, _)) = self.reader.document.book_index_progress() {
            let percent = (u64::from(bytes) * 100 / total.max(1)).min(99) as usize;
            self.canvas.fill(x, y, w * percent / 100, 10, 0);
            self.label(
                self.local("Индекс", "Index", "Индекс"),
                Area(383, y - 10, 72, 28),
                15,
                false,
                true,
            )?;
        }
        Ok(())
    }

    pub(super) fn reading_row(
        &mut self,
        library: &Library,
        name: &str,
        command: Command,
        area: Area,
    ) -> Result<()> {
        let Area(x, y, w, h) = area;
        if y == TOOLS {
            let label = match command {
                Command::Catalog(_) => "OPDS",
                Command::Rescan => self.local("Обновить", "Refresh", "Жаңарту"),
                _ => name,
            };
            self.canvas.action(command, x + w / 2, y + 35);
            let size = if label.chars().count() > 10 { 16 } else { 18 };
            self.label(label, Area(x + 11, y + 60, w - 22, 32), size, true, true)?;
        } else if let Command::Book(index) = command {
            let entry = &library.entries[index];
            if y != SHELF {
                self.canvas.fill(22, y, 436, 1, 0);
            }
            let progress = self
                .reader
                .state
                .books
                .get(&entry.metadata.id)
                .and_then(|state| state.progress_percent)
                .filter(|&p| p <= 100)
                .map(|p| format!("{p}%"))
                .or_else(|| {
                    super::super::library_view::progress(self.reader, entry, self.language)
                });
            let mid = y + h / 2;
            self.label(
                name,
                Area(24, mid - 29, if progress.is_some() { 334 } else { 432 }, 31),
                22,
                false,
                false,
            )?;
            self.label(
                &entry.metadata.author,
                Area(24, mid + 2, 344, 25),
                17,
                false,
                false,
            )?;
            if let Some(label) = progress {
                self.label(&label, Area(365, mid - 19, 90, 38), 18, false, true)?;
            }
        } else {
            self.label(
                self.local("Недавние", "Recent", "Соңғылар"),
                Area(22, y + 8, 390, 48),
                25,
                true,
                false,
            )?;
            self.canvas.chevron(444, y + h / 2, true, 0);
        }
        Ok(())
    }
}

//! Home screen on the native portrait display. One list defines focus order,
//! touch rectangles, console entries and shortcuts. No library scan or file
//! lookup is required to move focus.
use super::{
    Action, Canvas, CatalogEvent, Command, Effect, Kind, Language, LibraryScan, Panel, Reader,
    ReaderUi, Result, library_view::Icon,
};
use crate::{controller::CellStyle, state::HomeLayout};
mod layouts;
mod options;
#[cfg(test)]
mod tests;
use unicode_segmentation::UnicodeSegmentation;

const WIDTH: usize = 480;
const HEIGHT: usize = 800;
const GRID: usize = 456;
const ROW: usize = 84;
const COVER: (usize, usize) = (146, 218);

#[derive(Clone, Copy)]
pub(super) struct Area(
    pub(super) usize,
    pub(super) usize,
    pub(super) usize,
    pub(super) usize,
);
impl Area {
    pub(super) fn contains(self, x: usize, y: usize) -> bool {
        let Self(l, t, w, h) = self;
        (l..l + w).contains(&x) && (t..t + h).contains(&y)
    }
}

type Entry<'a> = (&'a str, Command, Area);

fn plural(n: usize, forms: [&'static str; 3]) -> &'static str {
    match (n % 100, n % 10) {
        (11..=14, _) => forms[2],
        (_, 1) => forms[0],
        (_, 2..=4) => forms[1],
        _ => forms[2],
    }
}

pub(super) fn progress_label(reader: &Reader, value: u8) -> String {
    if value == 0 && (reader.page_index() > 0 || reader.position().chapter > 0) {
        "<1%".into()
    } else {
        format!("{value}%")
    }
}

const TOOLS: usize = 696;

impl ReaderUi {
    /// Static frame left on the panel while the USB host owns the SD card.
    /// In that boot there is no reader process to handle on-screen controls.
    pub fn render_usb_storage(&self, reader: &Reader, levels: u16) -> Result<Vec<u8>> {
        let layout = reader.state.layout;
        let (width, height) = (layout.width as usize, layout.height as usize);
        if !(480..=2048).contains(&width) || !(480..=2048).contains(&height) {
            return Err(crate::Error::Layout("unsupported USB screen size"));
        }
        let mut view = Sheet {
            canvas: Canvas {
                pixels: vec![255; width * height],
                width,
            },
            reader,
            levels,
            language: self.language,
        };
        let gap = (height - 388) / 6;
        let x = width / 2;
        let y = gap;
        // Laptop, cable and reader.
        view.canvas.border(Area(x - 121, y + 6, 116, 78), 8, 4);
        view.canvas.fill(x - 130, y + 88, 134, 5, 0);
        view.canvas.fill(x - 82, y + 84, 40, 5, 0);
        view.canvas.icon(Icon::Books, x - 63, y + 46, 0);
        view.canvas.fill(x - 6, y + 52, 15, 12, 0);
        view.canvas.fill(x + 9, y + 56, 45, 4, 0);
        view.canvas.fill(x + 54, y + 52, 12, 12, 0);
        view.canvas.border(Area(x + 66, y, 64, 102), 9, 4);
        view.canvas.frame(x + 75, y + 10, 46, 74, 0);
        for i in 0..5 {
            view.canvas.fill(x + 83, y + 23 + 10 * i, 30, 2, 0);
        }
        view.canvas.fill(x + 90, y + 89, 16, 3, 0);

        let line = |top, h| Area(12, top, width - 24, h);
        let mut top = y + 102 + gap;
        view.label(
            view.local("USB-накопитель", "USB storage", "USB жинақтауышы"),
            line(top, 54),
            32,
            true,
            true,
        )?;
        top += 54 + gap;
        view.label(
            view.local(
                "Скопируйте книги в папку",
                "Copy books to this folder",
                "Кітаптарды мына қалтаға көшіріңіз",
            ),
            line(top, 36),
            22,
            false,
            true,
        )?;
        view.label("/folioink", line(top + 36, 44), 26, true, true)?;
        top += 80 + gap;
        view.label(
            view.local(
                "Закончив, выберите «Извлечь»",
                "When finished, choose Eject",
                "Содан кейін компьютерден",
            ),
            line(top, 38),
            22,
            true,
            true,
        )?;
        view.label(
            view.local(
                "на компьютере.",
                "on your computer.",
                "«Шығару» пәрменін таңдаңыз.",
            ),
            line(top + 38, 34),
            22,
            false,
            true,
        )?;
        top += 72 + gap;
        view.canvas.fill(x - 60, top, 120, 2, 0);
        view.label(
            view.local(
                "Если диск извлечён, а экран остался,",
                "If the drive is ejected but this screen stays,",
                "Диск шығарылып, экран өзгермесе,",
            ),
            line(top + 13, 34),
            18,
            false,
            true,
        )?;
        view.label(
            view.local(
                "удерживайте кнопку питания 3 с.",
                "hold the power button for 3 seconds.",
                "қуат түймесін 3 сек басыңыз.",
            ),
            line(top + 47, 33),
            18,
            false,
            true,
        )?;
        Ok(view.canvas.pixels)
    }

    /// The desktop's first scan yields to input and never replaces an open
    /// editor or detail view. A manual refresh takes over immediately.
    pub fn poll_initial_library(
        &mut self,
        reader: &Reader,
        job: &mut Option<LibraryScan>,
    ) -> Result<Effect> {
        if self.is_scanning() {
            *job = None;
        }
        let Some(scan) = job else {
            return Ok(Effect::Unchanged);
        };
        if self.is_busy()
            || self.book_list.details.is_some()
            || !matches!(
                self.panel,
                None | Some(Panel::Root | Panel::Library | Panel::Books)
            )
        {
            return Ok(Effect::Unchanged);
        }
        let Some(library) = scan.step_for(std::time::Duration::from_millis(6))? else {
            return Ok(Effect::Unchanged);
        };
        *job = None;
        let mut selection = self.selected;
        let focus = self.book_list.focus;
        // Follow a renamed book by ID, preferring the same file for duplicates.
        let selected_book = if self.panel == Some(Panel::Books)
            && focus.is_none()
            && let Some((_, Command::Book(index))) = self.rows(reader).get(selection)
        {
            let old = &self.library.entries[index];
            library
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.metadata.id == old.metadata.id)
                .min_by_key(|(_, e)| e.path != old.path)
                .map(|(i, _)| i)
        } else {
            None
        };
        self.replace_scanned_library(library);
        if self.panel == Some(Panel::Books) {
            self.enter_book_list(reader);
            self.book_list.focus = focus.filter(|header| match header {
                super::shelves::Header::Sort(tab) => self.book_list.tabs().contains(tab),
                _ => true,
            });
            if let super::Menu::Selection(_, order) = self.rows(reader) {
                selection = selected_book
                    .and_then(|index| order.iter().position(|&i| i == index))
                    .unwrap_or_else(|| selection.min(order.len().saturating_sub(1)));
            }
        }
        self.selected = selection;
        Ok(if self.panel.is_some() && !self.reading_tools {
            Effect::Redraw
        } else {
            Effect::Unchanged
        })
    }

    pub(super) fn other_root_command(
        &mut self,
        reader: &Reader,
        label: &str,
    ) -> Option<(usize, Command)> {
        if !self.home_active(reader) {
            return None;
        }
        // The console also exposes the full library menu by its old name.
        if self.language.labels().library.starts_with(label) {
            self.reading_tools = false;
            return Some((1, Command::Open(Panel::Library)));
        }
        if self.language.labels().recent.starts_with(label) {
            self.reading_tools = false;
            return Some((0, Command::Open(Panel::Recent)));
        }
        // A customized footer must not hide console commands such as --games.
        if reader.state.home.layout != HomeLayout::Classic
            && let Some((_, cmd)) = self
                .home_order(reader)
                .into_iter()
                .map(|key| self.home_action(key))
                .find(|(name, _)| name.starts_with(label))
        {
            self.reading_tools = false;
            return Some((0, cmd));
        }
        self.reading_tools = !self.reading_tools;
        let entry = self
            .home_items(reader)
            .into_iter()
            .enumerate()
            .find_map(|(i, (name, cmd, _))| name.starts_with(label).then_some((i, cmd)));
        if entry.is_none() {
            self.reading_tools = !self.reading_tools;
        }
        entry
    }

    fn reading_items(&self) -> Vec<Entry<'_>> {
        let l = self.language.labels();
        let mut rows = Vec::with_capacity(8);
        for (i, (label, panel)) in [
            (l.typography, Panel::Typography),
            (l.frontlight, Panel::Light),
            (l.contents, Panel::Contents),
            (l.bookmarks, Panel::Bookmarks),
            (l.book, Panel::Book),
        ]
        .into_iter()
        .enumerate()
        {
            rows.push((
                label,
                Command::Open(panel),
                Area(i * 96, TOOLS, 96, HEIGHT - TOOLS),
            ));
        }
        rows.extend([
            (
                self.language.tr3("Главная", "Home", "Басты бет"),
                Command::Home,
                Area(0, 0, 80, 80),
            ),
            (
                l.toggle_bookmark,
                Command::Reader(Action::ToggleBookmark),
                Area(400, 0, 80, 80),
            ),
            (l.resume, Command::Resume, Area(80, 0, 320, 80)),
        ]);
        rows
    }

    pub(super) fn home_active(&self, reader: &Reader) -> bool {
        self.panel == Some(Panel::Root) && self.error.is_none() && self.has_home(reader)
    }

    pub(super) fn has_home(&self, reader: &Reader) -> bool {
        let layout = reader.state.layout;
        (self.scan_root.is_some() || !self.library.entries.is_empty())
            && (layout.width, layout.height) == (WIDTH as u32, HEIGHT as u32)
    }

    fn reading_overlay(&self, reader: &mut Reader, levels: u16) -> Result<Vec<u8>> {
        let mut canvas = Canvas {
            pixels: reader.render(levels)?,
            width: WIDTH,
        };
        // Stop both panels in the nearest line gap, leaving complete lines
        // in their original positions. No extra chapter layout is performed.
        let mut top = 80;
        let mut bottom = 608;
        for line in &reader.page().lines {
            let y = (line.baseline - line.ascent).floor().max(0.) as usize;
            let end = (line.baseline + line.descent).ceil().max(0.) as usize;
            if y < 84 && end > 76 {
                top = (end + 3).min(162);
            }
            if y < 612 && end > 604 {
                bottom = y.saturating_sub(4).max(460);
            }
        }
        canvas.fill(0, 0, WIDTH, top, 255);
        canvas.fill(0, top - 2, WIDTH, 2, 0);
        canvas.fill(0, bottom, WIDTH, HEIGHT - bottom, 255);
        canvas.fill(0, bottom, WIDTH, 2, 0);
        let mut view = Sheet {
            reader,
            canvas,
            levels,
            language: self.language,
        };
        let mark = reader
            .state
            .books
            .get(&reader.document.metadata.id)
            .is_some_and(|book| {
                book.bookmarks
                    .iter()
                    .any(|b| b.location == reader.position())
            });
        let percent = reader.book_progress_percent();
        let (progress, summary) =
            if let Some((bytes, total, _)) = reader.document.book_index_progress() {
                let value = (u64::from(bytes) * 100 / total.max(1)).min(99);
                (
                    value as usize,
                    format!(
                        "{} {value}%",
                        view.local("Индексация", "Indexing", "Индекстеу")
                    ),
                )
            } else {
                let pages = if reader.is_indexed() {
                    format!(" / {}", reader.page_count())
                } else {
                    String::new()
                };
                let page = reader.page_index() + 1;
                let chapter = reader.position().chapter + 1;
                (
                    percent.unwrap_or(0) as usize,
                    format!(
                        "{} {chapter}    ·    {} {page}{pages}",
                        view.local("Глава", "Chapter", "Тарау"),
                        view.local("Стр.", "Page", "Бет")
                    ),
                )
            };
        let info_top = bottom + (TOOLS - bottom - 66) / 2;
        view.label(&summary, Area(22, info_top, 342, 37), 17, false, false)?;
        if let Some(value) = percent {
            view.label(
                &progress_label(reader, value),
                Area(380, info_top, 78, 37),
                18,
                true,
                true,
            )?;
        }
        let y = info_top + 47;
        view.canvas.frame(22, y, 436, 8, 0);
        view.canvas.fill(22, y, 436 * progress / 100, 8, 0);
        for (i, (_, command, Area(x, y, w, h))) in self.reading_items().into_iter().enumerate() {
            let selected = self.selected == i;
            let cx = x + w / 2;
            if selected {
                view.canvas.border(Area(x + 3, y + 3, w - 6, h - 10), 12, 2);
            }
            match command {
                Command::Home => {
                    for i in 0..16 {
                        view.canvas.fill(cx - 16 + i, 36 - i, 3, 3, 0);
                        view.canvas.fill(cx + 14 - i, 36 - i, 3, 3, 0);
                    }
                    view.canvas.fill(cx - 13, 34, 3, 21, 0);
                    view.canvas.fill(cx + 10, 34, 3, 21, 0);
                    view.canvas.fill(cx - 13, 52, 26, 3, 0);
                    view.canvas.frame(cx - 5, 40, 10, 15, 0);
                    view.canvas.fill(cx - 3, 52, 6, 3, 255);
                }
                Command::Resume => {
                    view.label(
                        &reader.document.metadata.title,
                        Area(x, 15, w, 40),
                        if reader.document.metadata.title.chars().take(22).count() > 20 {
                            18
                        } else {
                            20
                        },
                        true,
                        true,
                    )?;
                    for i in 0..7 {
                        view.canvas.fill(cx - 7 + i, 56 + i, 3, 2, 0);
                        view.canvas.fill(cx + 5 - i, 56 + i, 3, 2, 0);
                    }
                }
                Command::Reader(Action::ToggleBookmark) => {
                    view.canvas.action(Command::Open(Panel::Bookmarks), cx, 38);
                    if mark {
                        for i in 0..=10 {
                            for px in [cx - i, cx + i] {
                                view.canvas.fill(px, 26, 1, 20 + i * 6 / 10, 0);
                            }
                        }
                    }
                }
                Command::Open(panel) => {
                    let title = match panel {
                        Panel::Typography => view.local("Шрифт", "Font", "Қаріп"),
                        Panel::Light => view.local("Свет", "Light", "Жарық"),
                        Panel::Contents => view.local("Оглавление", "Contents", "Мазмұн"),
                        Panel::Bookmarks => view.local("Закладки", "Bookmarks", "Бетбелгі"),
                        _ => view.local("Ещё", "More", "Тағы"),
                    };
                    view.canvas.action(command, cx, y + 34);
                    view.label(title, Area(x + 4, y + 55, w - 8, 30), 14, selected, true)?;
                }
                _ => {}
            }
        }
        Ok(view.canvas.pixels)
    }

    fn home_items(&self, reader: &Reader) -> Vec<Entry<'_>> {
        if self.reading_tools {
            return self.reading_items();
        }
        let l = self.language.labels();
        let mut entries = Vec::with_capacity(14);
        if reader.state.home.layout == HomeLayout::Classic {
            entries.push((l.resume, Command::Resume, Area(0, 76, 480, 278)));
            for (index, key) in self.home_order(reader).into_iter().enumerate() {
                let (name, command) = self.home_action(key);
                entries.push((
                    name,
                    command,
                    Area(index % 2 * 240, GRID + index / 2 * ROW, 240, ROW),
                ));
            }
        } else {
            self.reading_home_entries(reader, &mut entries);
        }
        let right = if self.battery.is_some() || self.device_status.is_some() {
            368
        } else {
            476
        };
        // With OPDS in the bottom row, keep refresh alongside search.
        let refresh = self.catalog_available && self.scan_root.is_some();
        // Even with battery, sleep and search visible, keep a gap between
        // the wordmark and the first 54 × 76 button. Hits and ink share a centre.
        let button = if refresh { 54 } else { 74 };
        if self.catalog_available || self.scan_root.is_some() {
            entries.push((
                l.search,
                Command::Open(Panel::Search),
                Area(right - button, 0, button, 76),
            ));
        }
        if self.sleep_available {
            entries.push((
                l.sleep,
                Command::Sleep,
                Area(right - 2 * button, 0, button, 76),
            ));
        }
        if refresh {
            let x = right - (2 + usize::from(self.sleep_available)) * button;
            entries.push((l.rescan, Command::Rescan, Area(x, 0, button, 76)));
        }
        if let Some(status) = &self.device_status {
            entries.push((status, Command::Noop, Area(368, 0, 112, 76)));
        }
        entries
    }

    pub(super) fn home_menu(&self, reader: &Reader) -> Vec<(String, Command)> {
        self.home_items(reader)
            .into_iter()
            .map(|(name, command, _)| (name.into(), command))
            .collect()
    }

    pub(super) fn home_tap(
        &mut self,
        reader: &mut Reader,
        x: u32,
        y: u32,
    ) -> Result<super::Effect> {
        if !self.reading_tools
            && reader.state.home.layout == HomeLayout::Classic
            && Area(126, 355, 114, 97).contains(x as usize, y as usize)
        {
            return self.activate(reader, Command::Open(Panel::Recent));
        }
        let hit = self
            .home_items(reader)
            .into_iter()
            .enumerate()
            .find(|(_, (_, _, area))| area.contains(x as usize, y as usize));
        if let Some((i, (_, command, _))) = hit {
            self.selected = i;
            self.activate(reader, command)?;
            return Ok(super::Effect::Redraw);
        }
        if self.reading_tools || y < 76 {
            return self.back(reader);
        }
        Ok(super::Effect::Unchanged)
    }

    pub(super) fn render_home(&self, reader: &mut Reader, levels: u16) -> Result<Vec<u8>> {
        if self.reading_tools {
            return self.reading_overlay(reader, levels);
        }
        let mut canvas = Canvas {
            pixels: vec![255; WIDTH * HEIGHT],
            width: WIDTH,
        };
        let classic = reader.state.home.layout == HomeLayout::Classic;
        let empty = self.library.entries.is_empty();
        if reader.state.home.cover && (classic || !empty) {
            layouts::cover(&mut canvas, reader, levels);
        }
        let mut view = Sheet {
            canvas,
            reader,
            levels,
            language: self.language,
        };
        view.canvas.header_icon(Icon::Read, 34, 36);
        view.label("FolioInk", Area(57, 11, 146, 49), 30, true, false)?;
        let entries = self.home_items(reader);
        let selected = self.selected.min(entries.len() - 1);
        if classic {
            view.current(selected == 0)?;
            view.stats(self.library.entries.len())?;
            view.canvas.fill(20, GRID - 2, 440, 2, 0);
            for y in 0..4 {
                if y > 0 {
                    view.canvas.fill(22, GRID + y * ROW, 436, 1, 0);
                }
                view.canvas.fill(240, GRID + y * ROW + 20, 1, ROW - 40, 0);
            }
        } else {
            view.reading_home(&self.library, selected == 0, &entries)?;
        }
        for (i, (name, command, area)) in entries.into_iter().enumerate().skip(1) {
            let Area(x, y, w, h) = area;
            let (cx, cy) = (x + w / 2, y + h / 2);
            if selected == i {
                view.canvas
                    .border(Area(x + 6, y + 6, w - 12, h - 12), 10, 2);
            }
            if !classic && y > 0 {
                view.reading_row(&self.library, name, command, area)?;
                continue;
            }
            match command {
                Command::Open(Panel::Search) if y == 0 => {
                    view.canvas.header_icon(Icon::Search, cx, cy)
                }
                Command::Rescan if y == 0 => view.canvas.header_icon(Icon::Refresh, cx, cy),
                Command::Sleep => view.canvas.header_glyph(cx, cy, Canvas::moon),
                Command::Noop => {
                    if i == selected {
                        view.canvas.fill(16, 8, 190, 60, 255);
                        view.label(name, Area(18, 9, 186, 57), 14, false, false)?;
                    }
                }
                _ => {
                    let title = match command {
                        Command::Open(Panel::Recent) => {
                            view.local("Недавние", "Recent", "Соңғылар")
                        }
                        Command::Rescan => view.local("Обновить", "Refresh", "Жаңарту"),
                        _ => name,
                    };
                    view.canvas.action(command, x + 39, cy);
                    let size = if matches!(command, Command::Catalog(_)) {
                        18
                    } else {
                        20
                    };
                    view.label(title, Area(x + 69, y + 21, 157, 42), size, false, false)?;
                }
            }
        }
        if let Some(percent) = self.battery {
            view.label(
                &format!("{percent}%"),
                Area(374, 17, 55, 38),
                16,
                true,
                true,
            )?;
            view.canvas.frame(432, 28, 28, 17, 0);
            view.canvas.fill(460, 33, 3, 7, 0);
            view.canvas.fill(436, 32, 20 * percent as usize / 100, 9, 0);
        } else if self.device_status.is_some() {
            view.canvas.header_icon(Icon::Errors, 424, 37);
        }
        Ok(view.canvas.pixels)
    }
}

pub(super) struct Sheet<'a> {
    pub(super) canvas: Canvas,
    pub(super) reader: &'a Reader,
    pub(super) levels: u16,
    pub(super) language: Language,
}
impl Sheet<'_> {
    pub(super) fn local(
        &self,
        ru: &'static str,
        en: &'static str,
        kk: &'static str,
    ) -> &'static str {
        self.language.tr3(ru, en, kk)
    }
    pub(super) fn label(
        &mut self,
        text: &str,
        area: Area,
        size: u32,
        bold: bool,
        center: bool,
    ) -> Result<()> {
        self.styled_label(text, area, CellStyle::Label { size, bold }, center)
    }
    fn styled_label(
        &mut self,
        text: &str,
        area: Area,
        style: CellStyle,
        center: bool,
    ) -> Result<()> {
        let Area(x, y, w, h) = area;
        let stride = (w + 40).max(80);
        let text = &text[..text
            .grapheme_indices(true)
            .nth(96)
            .map_or(text.len(), |(at, _)| at)];
        if text.is_empty() {
            return Ok(());
        }
        let rendered =
            self.reader
                .render_styled_cell(text, stride as u32, h as u32, self.levels, style)?;
        let mut left = stride;
        let mut right = 0;
        for row in rendered.chunks_exact(stride) {
            if let Some(first) = row.iter().position(|v| *v != 255) {
                left = left.min(first);
                right = right.max(row.iter().rposition(|v| *v != 255).unwrap() + 1);
            }
        }
        let span = right.saturating_sub(left).min(w);
        if span == 0 {
            return Ok(());
        }
        let target = x + if center { (w - span) / 2 } else { 0 };
        for (i, row) in rendered.chunks_exact(stride).enumerate() {
            let at = (y + i) * self.canvas.width + target;
            self.canvas.pixels[at..at + span].copy_from_slice(&row[left..left + span]);
        }
        Ok(())
    }

    fn current(&mut self, selected: bool) -> Result<()> {
        self.canvas
            .border(Area(16, 84, 448, 262), 15, if selected { 3 } else { 1 });
        let meta = &self.reader.document.metadata;
        let left = if self.reader.state.home.cover {
            201
        } else {
            36
        };
        let width = 442 - left;
        self.label(
            self.local("СЕЙЧАС ЧИТАЮ", "NOW READING", "ҚАЗІР ОҚЫП ЖАТЫРМЫН"),
            Area(left, 101, width, 23),
            14,
            true,
            false,
        )?;
        self.home_title(Area(left, 126, width, 59), 23, 2, false)?;
        // Keep co-authors together as individual names, including bylines
        // that use surname first. No guesses about name order are needed.
        if let [first, second, rest @ ..] = meta.tags.authors.as_slice() {
            self.label(first, Area(left, 185, width, 20), 16, false, false)?;
            let second = if rest.is_empty() {
                second.to_owned()
            } else {
                format!("{second} +{}", rest.len())
            };
            self.label(&second, Area(left, 205, width, 20), 16, false, false)?;
        } else {
            self.label(&meta.author, Area(left, 185, width, 40), 16, false, false)?;
        }
        let pct = self.reader.book_progress_percent();
        let (done, text) =
            if let Some((bytes, total, _)) = self.reader.document.book_index_progress() {
                let value = (u64::from(bytes) * 100 / total.max(1)).min(99);
                (
                    value as usize,
                    format!(
                        "{}  {value}%",
                        self.local("Индексация", "Indexing", "Индекстеу")
                    ),
                )
            } else {
                let page = self.reader.page_index() + 1;
                let text = format!(
                    "{} {}   ·   {} {page}",
                    self.local("Глава", "Ch.", "Тарау"),
                    self.reader.position().chapter + 1,
                    self.local("стр.", "p.", "бет")
                );
                (pct.unwrap_or(0) as usize, text)
            };
        self.canvas.frame(left, 227, width, 8, 0);
        self.canvas.fill(left, 227, width * done / 100, 8, 0);
        self.label(&text, Area(left, 239, width - 63, 30), 15, false, false)?;
        if let Some(value) = pct {
            self.label(
                &progress_label(self.reader, value),
                Area(387, 239, 57, 30),
                16,
                true,
                true,
            )?;
        }
        self.canvas.border(Area(left, 280, width, 45), 11, 2);
        self.label(
            self.local("Продолжить", "Continue", "Жалғастыру"),
            Area(left + 9, 282, width - 59, 40),
            19,
            true,
            true,
        )?;
        self.canvas.fill(395, 301, 19, 3, 0);
        self.canvas.chevron(412, 302, true, 0);
        Ok(())
    }
    fn stats(&mut self, count: usize) -> Result<()> {
        let books = &self.reader.state.books;
        let opened =
            books.len() + usize::from(!books.contains_key(&self.reader.document.metadata.id));
        let marks: usize = books.values().map(|b| b.bookmarks.len()).sum();
        let clips: usize = books.values().map(|b| b.clippings.len()).sum();
        for (i, (n, name)) in [
            (
                count,
                self.local(
                    plural(count, ["Книга", "Книги", "Книг"]),
                    if count == 1 { "Book" } else { "Books" },
                    "Кітап",
                ),
            ),
            (opened, self.local("Открыто", "Opened", "Ашылды")),
            (
                marks,
                self.local(
                    plural(marks, ["Закладка", "Закладки", "Закладок"]),
                    if marks == 1 { "Bookmark" } else { "Bookmarks" },
                    "Бетбелгі",
                ),
            ),
            (
                clips,
                self.local(
                    plural(clips, ["Цитата", "Цитаты", "Цитат"]),
                    if clips == 1 { "Clipping" } else { "Clippings" },
                    "Үзінді",
                ),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 12 + i * 114;
            if i > 0 {
                self.canvas.fill(x, 375, 1, 54, 0);
            }
            self.label(&n.to_string(), Area(x, 361, 114, 44), 27, true, true)?;
            self.label(name, Area(x, 404, 114, 32), 16, false, true)?;
        }
        Ok(())
    }
}
impl Canvas {
    pub(super) fn border(&mut self, area: Area, r: usize, weight: usize) {
        let Area(x, y, w, h) = area;
        let inset = |i: usize| r - ((r * r - r.saturating_sub(i).pow(2)) as u32).isqrt() as usize;
        for i in 0..h {
            let dy = i.min(h - 1 - i);
            let dx = inset(dy);
            if dy < weight {
                self.fill(x + dx, y + i, w - 2 * dx, 1, 0);
            } else {
                let t = weight + inset(dy - weight) - dx;
                self.fill(x + dx, y + i, t, 1, 0);
                self.fill(x + w - dx - t, y + i, t, 1, 0);
            }
        }
    }

    // Reuse the library glyphs at 24 px without reducing the hit areas.
    fn header_icon(&mut self, icon: Icon, cx: usize, cy: usize) {
        self.header_glyph(cx, cy, |canvas, x, y| canvas.icon(icon, x, y, 0));
    }

    fn header_glyph(&mut self, cx: usize, cy: usize, draw: impl FnOnce(&mut Self, usize, usize)) {
        let mut glyph = Canvas {
            width: 34,
            pixels: vec![255; 34 * 34],
        };
        draw(&mut glyph, 17, 17);
        for y in 0..24 {
            for x in 0..24 {
                let source = |i: usize| 1 + (4 * i).div_ceil(3);
                let ink = glyph.pixels[source(y) * glyph.width + source(x)];
                self.fill(cx + x - 12, cy + y - 12, 1, 1, ink);
            }
        }
    }

    pub(super) fn moon(&mut self, x: usize, y: usize) {
        for b in -15i32..=15 {
            for a in -15i32..=15 {
                if a * a + b * b <= 225 && (a - 6).pow(2) + (b + 5).pow(2) > 169 {
                    self.fill((x as i32 + a) as usize, (y as i32 + b) as usize, 1, 1, 0);
                }
            }
        }
    }

    pub(super) fn action(&mut self, command: Command, x: usize, y: usize) {
        match command {
            Command::Open(Panel::Games) => self.die(x, y, 32, 5),
            Command::Open(Panel::Books) => self.icon(Icon::Books, x, y, 0),
            Command::Open(Panel::Recent) => self.icon(Icon::Clock, x, y, 0),
            Command::Open(Panel::Book | Panel::HomeMore) => {
                for dx in [0, 11, 22] {
                    self.ring(x + dx - 11, y, 3, 0);
                }
            }
            Command::Open(Panel::Groups(Kind::Authors)) => self.icon(Icon::Author, x, y, 0),
            Command::Open(Panel::Groups(Kind::Series)) => self.icon(Icon::Series, x, y, 0),
            Command::Open(Panel::Groups(Kind::Genres)) => self.icon(Icon::Genre, x, y, 0),
            Command::Open(Panel::Folders) => self.icon(Icon::Folder, x, y, 0),
            Command::Open(Panel::Search) => self.icon(Icon::Search, x, y, 0),
            Command::Rescan => self.icon(Icon::Refresh, x, y, 0),
            Command::Open(Panel::Contents) => {
                for dy in [0, 10, 20] {
                    self.fill(x - 14, y + dy - 12, 4, 4, 0);
                    self.fill(x - 5, y + dy - 12, 20, 3, 0);
                }
            }
            Command::Open(Panel::Bookmarks) => {
                self.fill(x - 11, y - 14, 22, 3, 0);
                for sign in [-1, 1] {
                    self.fill((x as i32 + sign * 10 - 1) as usize, y - 14, 3, 29, 0);
                    for i in 0..=10 {
                        self.fill(
                            (x as i32 + sign * i - 1) as usize,
                            y + 6 + (i as usize * 6 / 10),
                            3,
                            3,
                            0,
                        );
                    }
                }
            }
            Command::Open(Panel::Settings) => {
                for (dy, k) in [(0, 7), (11, 21), (22, 11)] {
                    self.fill(x - 14, y + dy - 12, 29, 3, 0);
                    self.fill(x + k - 18, y + dy - 15, 9, 9, 255);
                    self.ring(x + k - 14, y + dy - 11, 5, 0);
                }
            }
            Command::Open(Panel::Light) => {
                self.ring(x, y, 9, 0);
                for d in [0, 28] {
                    self.fill(x + d - 15, y - 1, 4, 3, 0);
                    self.fill(x - 1, y + d - 15, 3, 4, 0);
                    for k in [0, 20] {
                        self.fill(x + k - 11, y + 10 * d / 14 - 11, 3, 3, 0);
                    }
                }
            }
            Command::Open(Panel::Typography) => {
                for (dx, dy, w) in [(0, 0, 21), (17, 9, 14)] {
                    self.fill(x + dx - 15, y + dy - 12, w, 3, 0);
                    self.fill(x + dx + w / 2 - 16, y + dy - 12, 3, 25 - dy, 0);
                    self.fill(x + dx + w / 2 - 20, y + 11, 11, 3, 0);
                }
            }
            Command::Catalog(_) => {
                for dy in [0, 16] {
                    for dx in [0, 16] {
                        self.frame(x + dx - 14, y + dy - 14, 13, 13, 0);
                    }
                }
            }
            _ => {}
        }
    }

    /// A monochrome woodcut, drawn only for books without a decodable cover.
    fn landscape(&mut self, x: usize, y: usize) {
        let (w, h) = COVER;
        self.frame(x, y, w, h, 0);
        self.frame(x + 5, y + 5, w - 10, h - 10, 0);
        for (dx, dy) in [(24, 28), (51, 58), (83, 21), (118, 78), (124, 39), (34, 88)] {
            self.fill(x + dx, y + dy - 3, 1, 7, 0);
            self.fill(x + dx - 3, y + dy, 7, 1, 0);
            self.fill(x + dx - 1, y + dy - 1, 3, 3, 0);
        }
        for row in -22i32..=22 {
            let side = ((22 * 22 - row * row) as u32).isqrt() as usize;
            if row < 4 || row % 3 == 0 {
                self.fill(
                    x + 89 - side,
                    (y as i32 + 57 + row) as usize,
                    side * 2 + 1,
                    1,
                    0,
                );
            }
        }
        for dx in 8..w - 8 {
            let far = 79 + dx.abs_diff(53) * 9 / 10;
            let near = 99 + dx.abs_diff(102) * 8 / 10;
            let base = 140 + dx.abs_diff(31) / 3;
            for dy in far.min(near)..h - 8 {
                let ink = if dy >= base {
                    dy > base + 7 && (dx + dy * 3) % 9 < 2
                } else if dy >= near {
                    (dx < 102 || dy < near + 14) && (dx + dy) % 4 != 0
                } else {
                    dy < far + 3 || (dy > far + 9 && (dx + dy * 2) % 6 < 2)
                };
                if ink {
                    self.fill(x + dx, y + dy, 1, 1, 0);
                }
            }
        }
        for (dx, dy, s) in [
            (21, 139, 39),
            (42, 121, 57),
            (60, 153, 31),
            (108, 151, 46),
            (124, 131, 62),
        ] {
            self.fill(x + dx - 1, y + dy, 3, s + 4, 0);
            for j in 0..s {
                let n = j / 8 + (j % (s / 3)) / 3;
                self.fill(x + dx - n, y + dy + j, n * 2 + 1, 1, 0);
            }
        }
    }
}

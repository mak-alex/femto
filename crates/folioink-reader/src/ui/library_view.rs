//! Library shelves retain the ordinary menu grid and button order. Only the
//! visible rows are drawn. Icons use strokes, independent of font coverage.
use super::{
    Canvas, CatalogIcon, Command, Effect, Kind, Language, Panel, Reader, ReaderUi, Result,
    home::Area,
    shelves::{self, Header, Tab},
};
use crate::{
    controller::CellStyle,
    document::BookTags,
    menu::Geometry,
    state::{LibraryEntry, library_key},
};
use std::fmt::Write;
use unicode_segmentation::UnicodeSegmentation;

pub(super) const EDGE: u32 = 80;
pub(super) const CLEAR_WIDTH: u32 = 48;
const JUMP_PAGES: usize = 4;

pub(super) fn tabs_top(header_height: u32) -> u32 {
    header_height * 11 / 20
}

impl Panel {
    pub(super) fn has_book_cards(self) -> bool {
        matches!(
            self,
            Self::Members(_, _) | Self::Books | Self::Recent | Self::Results | Self::Folder(_)
        )
    }

    pub(super) fn is_shelf(self) -> bool {
        matches!(
            self,
            Self::Library
                | Self::Catalog
                | Self::Groups(_)
                | Self::Filter(_)
                | Self::Members(_, _)
                | Self::Books
                | Self::Recent
                | Self::Results
                | Self::Folders
                | Self::Folder(_)
        )
    }
}

// The header and footer keep their normal touch areas. Only the central
// list gets taller rows, with the same rounding for drawing and hit tests.
pub(super) fn filters_height(grid: &Geometry) -> u32 {
    if grid.height() >= 480 { 52 } else { 0 }
}

fn body(grid: &Geometry, books: bool) -> (u32, u32) {
    let top = grid.row(1).0 + if books { filters_height(grid) } else { 0 };
    (top, grid.row(grid.rows - 1).0 - top)
}

impl ReaderUi {
    pub(super) fn list_items(&self, grid: &Geometry) -> usize {
        if self.panel.is_some_and(Panel::has_book_cards) {
            let books = self.panel == Some(Panel::Books);
            let min_height = if books && filters_height(grid) > 0 {
                134
            } else {
                146
            };
            (body(grid, books).1 as usize / min_height).clamp(1, grid.items)
        } else {
            grid.items
        }
    }
}

fn card_row(grid: &Geometry, count: usize, row: usize, books: bool) -> (usize, usize) {
    let (top, height) = body(grid, books);
    let start = height as usize * row / count;
    (
        top as usize + start,
        height as usize * (row + 1) / count - start,
    )
}

pub(super) fn card_at(grid: &Geometry, count: usize, y: u32, books: bool) -> usize {
    let (top, height) = body(grid, books);
    (((y - top + 1) as usize * count) - 1) / height as usize
}

/// The two outer 80-pixel targets always step one page. On a long list
/// the track between them lets the reader jump across the collection.
pub(super) fn jump_page(x: u32, width: u32, pages: usize) -> Option<usize> {
    (pages >= JUMP_PAGES && (EDGE..width - EDGE).contains(&x)).then(|| {
        let span = (width - 2 * EDGE - 1) as usize;
        ((x - EDGE) as usize * (pages - 1) + span / 2) / span
    })
}

struct Shelf<'a> {
    canvas: Canvas,
    reader: &'a Reader,
    levels: u16,
    previous_author: Option<usize>,
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

impl Shelf<'_> {
    // Crop the cell's built-in margins to share the same text edges across
    // font sizes. Return the ink bounds so short titles and series can
    // keep their metadata close without a second layout or rasterization.
    fn label(
        &mut self,
        text: &str,
        rect: (usize, usize, usize, usize),
        size: u32,
        bold: bool,
        align: Align,
    ) -> Result<(usize, usize)> {
        if text.is_empty() {
            return Ok((0, 0));
        }
        let (x, y, width, height) = rect;
        let text = &text[..text
            .grapheme_indices(true)
            .nth(96)
            .map_or(text.len(), |(n, _)| n)];
        let stride = (width + 40).min(self.canvas.width).max(80);
        let cell = self.reader.render_styled_cell(
            text,
            stride as u32,
            height as u32,
            self.levels,
            CellStyle::Label { size, bold },
        )?;
        let (mut left, mut right) = (stride, 0);
        let (mut first, mut last) = (height, 0);
        for (dy, row) in cell.chunks_exact(stride).enumerate() {
            if let Some(start) = row.iter().position(|&v| v != 255) {
                first = first.min(dy);
                last = dy + 1;
                left = left.min(start);
                right = right.max(row.iter().rposition(|&v| v != 255).unwrap() + 1);
            }
        }
        if right <= left {
            return Ok((0, 0));
        }
        let span = (right - left).min(width);
        let target = x + match align {
            Align::Left => 0,
            Align::Center => (width - span) / 2,
            Align::Right => width - span,
        };
        for (offset, row) in cell.chunks_exact(stride).enumerate() {
            let dest = &mut self.canvas.pixels[(y + offset) * self.canvas.width + target..][..span];
            dest.copy_from_slice(&row[left..left + span]);
        }
        Ok((span, last - first))
    }

    fn tabs(&mut self, ui: &ReaderUi, top: usize, height: usize) -> Result<()> {
        let width = self.canvas.width;
        let list = &ui.book_list;
        let tabs = list.tabs();
        for (i, &tab) in tabs.iter().enumerate() {
            let x = i * width / tabs.len();
            let w = (i + 1) * width / tabs.len() - x;
            let active = list.tab == tab;
            let narrow = w < 144;
            let arrow = if active { 14 } else { 0 };
            let label = tab.label(ui.language);
            let size = if !narrow {
                20
            } else if active && label.chars().count() >= 8 {
                15
            } else {
                16
            };
            self.label(
                label,
                (x + 10, top, w - 20 - arrow, height),
                size,
                active,
                Align::Center,
            )?;
            if active {
                let down = list.reversed ^ (tab == Tab::Recent);
                let r = if narrow { 4 } else { 6 };
                for row in 0..=r {
                    let dy = if down { row } else { r - row };
                    self.canvas.fill(
                        x + w - 11 - 2 * r + row,
                        top + height / 2 - r / 2 + dy,
                        1 + 2 * (r - row),
                        1,
                        0,
                    );
                }
                self.canvas
                    .border(Area(x + 4, top + 3, w - 8, height - 6), 9, 3);
            }
            if list.focus == Some(Header::Sort(tab)) {
                self.canvas.fill(x + 12, top + height - 5, w - 24, 5, 0);
            }
        }
        self.canvas.rule(top - 1);
        self.canvas.rule(top + height - 1);
        Ok(())
    }

    fn filters(&mut self, ui: &ReaderUi, top: usize, height: usize) -> Result<()> {
        if height == 0 {
            return Ok(());
        }
        let width = self.canvas.width;
        let mid = top + height / 2;
        let choices = [(Kind::Series, Icon::Series), (Kind::Genres, Icon::Genre)];
        for (i, (kind, icon)) in choices.into_iter().enumerate() {
            let x = i * width / 2;
            let end = (i + 1) * width / 2;
            let active = ui.book_list.filter_label(kind);
            self.canvas.icon(icon, x + 32, mid, 0);
            let label_width = end - x - 58 - CLEAR_WIDTH as usize;
            let mut label = active.unwrap_or_else(|| kind.filter_title(ui.language));
            // On narrow displays prefer the specific cycle over a long
            // universe prefix. The full name remains on each book card.
            if kind == Kind::Series
                && label.chars().count() * 11 > 2 * label_width
                && let Some((_, suffix)) = label.rsplit_once(':')
                && !suffix.trim().is_empty()
            {
                label = suffix.trim();
            }
            self.label(
                label,
                (x + 58, mid - 22, label_width, 44),
                if active.is_some() { 17 } else { 20 },
                active.is_some(),
                Align::Left,
            )?;
            let cx = end - CLEAR_WIDTH as usize / 2;
            if active.is_some() {
                for d in 0..15 {
                    self.canvas.fill(cx + d - 8, mid - 8 + d, 3, 3, 0);
                    self.canvas.fill(cx + d - 8, mid + 6 - d, 3, 3, 0);
                }
            } else {
                for d in 0..8 {
                    self.canvas.fill(cx - d - 1, mid + 2 - d, 3, 3, 0);
                    self.canvas.fill(cx + d - 1, mid + 2 - d, 3, 3, 0);
                }
            }
            if ui.book_list.focus == Some(Header::Filter(kind)) {
                self.canvas
                    .border(Area(x + 4, top + 3, end - x - 8, height - 6), 9, 3);
            }
        }
        self.canvas.fill(width / 2, top + 8, 1, height - 16, 0);
        self.canvas.rule(top + height - 1);
        Ok(())
    }

    fn page_bar(
        &mut self,
        top: usize,
        height: usize,
        start: usize,
        count: usize,
        total: usize,
    ) -> Result<()> {
        let page = start / count;
        let pages = total.div_ceil(count);
        if pages <= 1 {
            return Ok(());
        }
        let width = self.canvas.width;
        let edge = EDGE as usize;
        let mid = top + height / 2;
        if page > 0 {
            self.canvas.chevron(edge / 2, mid, false, 0);
        }
        if page + 1 < pages {
            self.canvas.chevron(width - edge / 2, mid, true, 0);
        }
        let seek = pages >= JUMP_PAGES;
        let span = width - edge * 2;
        self.label(
            &format!("{}–{} / {total}", start + 1, (start + count).min(total)),
            (edge, top, span, if seek { height * 2 / 3 } else { height }),
            20,
            false,
            Align::Center,
        )?;
        self.canvas.fill(20, top, width - 40, 2, 0);
        if seek {
            let y = top + height * 7 / 10;
            self.canvas.fill(edge, y, span, 2, 0);
            let x = edge + page * (span - 1) / (pages - 1);
            self.canvas.fill(x - 6, y - 6, 13, 14, 0);
        }
        Ok(())
    }

    fn book(
        &mut self,
        ui: &ReaderUi,
        panel: Panel,
        i: usize,
        row: usize,
        (y, h): (usize, usize),
        selected: bool,
    ) -> Result<()> {
        let entry = &ui.library.entries[i];
        let meta = &entry.metadata;
        let width = self.canvas.width;
        let current = meta.id == self.reader.document.metadata.id;
        let by_author = panel == Panel::Books && ui.book_list.tab == Tab::Author;
        let by_volume = (panel == Panel::Books && ui.book_list.tab == Tab::Volume)
            || matches!(panel, Panel::Members(Kind::Series, _));
        let x = if by_volume {
            90
        } else if by_author {
            66
        } else {
            30
        };
        let end = width - EDGE as usize;
        let text_w = end - x - 10;
        let top = y + (h - 122) / 2;
        let selected_series = match panel {
            Panel::Members(Kind::Series, index) => ui
                .groups
                .get(index)
                .and_then(|group| group.series_for_row(&ui.library, row)),
            Panel::Books => ui.book_list.selected_series(&ui.library, i),
            _ => None,
        };
        let series = selected_series.or_else(|| meta.tags.series.first());
        // Reserve a separate cell for the volume. Truncating a long series
        // name must never hide the number the reader is looking for.
        let volume = series
            .and_then(|s| s.number.as_deref())
            .filter(|n| !n.is_empty())
            .or_else(|| selected_series.and_then(|_| shelves::title_volume(&meta.title)));
        // A dedicated column makes the reading order visible even if the
        // title or series wraps. Keep unusual long labels in the caption.
        let roman = volume
            .filter(|_| by_volume)
            .and_then(crate::document::roman)
            .map(|n| n.to_string());
        let number = roman.as_deref().or(volume).unwrap_or("—");
        let column = by_volume && number.chars().count() <= 5;
        let caption_volume = volume.filter(|_| !column);
        let reserved =
            caption_volume.map_or(0, |n| (36 + n.chars().count() * 13).clamp(60, text_w / 3));
        let series_width = text_w - reserved;
        let long_series = series.is_some_and(|s| s.name.chars().count() * 11 > series_width);
        let mut heading_height = 0;
        let title_top = if by_author {
            let (key, author) = ui.book_list.author_heading(&ui.library, i);
            if self.previous_author != Some(key) {
                self.previous_author = Some(key);
                let heading = if !author.is_empty() {
                    author
                } else if ui.language == Language::Kazakh {
                    "Авторы белгісіз"
                } else if ui.language == Language::Russian {
                    "Без автора"
                } else {
                    "Unknown author"
                };
                self.label(heading, (28, top, end - 38, 28), 20, true, Align::Left)?;
                heading_height = top - y + 25;
                top + 31
            } else {
                top + 15
            }
        } else {
            top
        };
        if selected {
            self.canvas
                .highlight(y + heading_height, h - heading_height);
        }
        let center_y = title_top + 28;
        if by_author {
            self.canvas.icon(Icon::Book, 41, center_y, 0);
        } else if column {
            let size = match number.chars().count() {
                0..=2 => 26,
                3 => 22,
                4 => 18,
                _ => 16,
            };
            self.label(number, (20, title_top, 62, 58), size, true, Align::Center)?;
        }
        let title = meta.title.as_str();
        let size = if by_author { 22 } else { 21 };
        let title_height = if long_series { 54 } else { 58 };
        // Keep the two names in bilingual titles on distinct lines.
        let (local, original) = title.split_once(" / ").unwrap_or((title, ""));
        let compact = if !original.is_empty() && local.chars().count() * 14 <= text_w {
            self.label(
                local,
                (x, title_top, text_w, title_height - 27),
                size,
                !by_author,
                Align::Left,
            )?;
            self.label(
                original,
                (x, title_top + title_height - 27, text_w, 27),
                18,
                false,
                Align::Left,
            )?;
            0
        } else {
            let (_, ink_height) = self.label(
                local,
                (x, title_top, text_w, title_height),
                size,
                !by_author,
                Align::Left,
            )?;
            if ink_height <= 27 { 14 } else { 0 }
        };
        let subline = title_top + if long_series { 55 } else { 61 } - compact;
        if !by_author {
            self.label(
                &author_caption(entry, text_w),
                (x, subline, text_w, 29),
                18,
                false,
                Align::Left,
            )?;
        }
        let caption_y = subline + if by_author { 0 } else { 31 };
        let (caption_h, caption_size) = if long_series { (36, 15) } else { (28, 17) };
        if by_author && meta.tags.authors.len() > 1 {
            self.label(
                &format!("+{}", meta.tags.authors.len() - 1),
                (21, caption_y, 40, caption_h),
                15,
                true,
                Align::Center,
            )?;
        }
        if let Some(series) = series {
            let (span, _) = self.label(
                &series.name,
                (x, caption_y, series_width, caption_h),
                caption_size,
                false,
                Align::Left,
            )?;
            if let Some(n) = caption_volume {
                self.label(
                    &format!("·  {n}"),
                    (x + span + 12, caption_y, reserved - 12, caption_h),
                    17,
                    false,
                    Align::Left,
                )?;
            }
        }
        let center = width - 48;
        self.canvas.ring(center, center_y, 14, 0);
        self.canvas.fill(center - 1, center_y - 2, 3, 10, 0);
        self.canvas.fill(center - 1, center_y - 7, 3, 3, 0);
        if current {
            for dx in 0..12usize {
                self.canvas
                    .fill(end - 7 + dx, center_y - 10, 1, 13 + dx.abs_diff(6), 0);
            }
        }
        let format = format_name(entry);
        self.label(
            &format,
            (end - 10, caption_y, 84, caption_h),
            if format.len() > 4 { 14 } else { 16 },
            true,
            Align::Center,
        )?;
        if let Some(position) = progress(self.reader, entry, ui.language) {
            self.label(
                &position,
                (end - 10, if by_author { top } else { subline }, 84, 29),
                16,
                true,
                Align::Center,
            )?;
        }
        Ok(())
    }
}

impl ReaderUi {
    pub(super) fn render_shelf(
        &self,
        reader: &Reader,
        levels: u16,
        panel: Panel,
        title: &str,
    ) -> Result<Vec<u8>> {
        let labels = self.language.labels();
        let (entries, selection) = self.menu(reader);
        let layout = reader.state.layout;
        let grid = Geometry::new(layout.width, layout.height)?;
        let row = |i| {
            let (y, h) = grid.row(i);
            (y as usize, h as usize)
        };
        let (w, h) = (layout.width as usize, layout.height as usize);
        let mut shelf = Shelf {
            reader,
            levels,
            previous_author: None,
            canvas: Canvas {
                pixels: vec![255; w * h],
                width: w,
            },
        };
        if let Some(info) = &self.book_list.details {
            shelf.details(info, self.language, h)?;
            return Ok(shelf.canvas.pixels);
        }
        let (_, hh) = row(0);
        let heading = if self.is_opening() {
            labels.opening_book
        } else {
            self.error.as_deref().unwrap_or(title)
        };
        let books = panel == Panel::Books;
        let genres = panel == Panel::Groups(Kind::Genres) && self.error.is_none();
        let header = if books || genres {
            tabs_top(hh as u32) as usize
        } else {
            hh
        };
        let refresh = books && self.book_list.show_refresh;
        let buttons = if panel == Panel::Catalog && !self.is_busy() {
            0
        } else if self.is_busy() {
            1
        } else {
            1 + usize::from(books) + usize::from(refresh)
        };
        let edge = EDGE as usize;
        shelf.canvas.icon(Icon::Back, 32, header / 2, 0);
        let compact = heading.chars().count() > if refresh && w <= 480 { 10 } else { 20 };
        shelf.label(
            heading,
            (60, 0, w - 60 - buttons * edge - 6, header),
            if compact {
                22
            } else if books {
                25
            } else {
                28
            },
            true,
            Align::Left,
        )?;
        if !self.is_busy() && panel != Panel::Catalog {
            shelf.canvas.icon(Icon::Read, w - edge / 2, header / 2, 0);
            if books {
                shelf
                    .canvas
                    .icon(Icon::Search, w - 3 * edge / 2, header / 2, 0);
                if self.book_list.focus == Some(Header::Search) {
                    shelf
                        .canvas
                        .frame(w - 2 * edge + 3, 2, edge - 6, header - 5, 0);
                }
                if refresh {
                    shelf
                        .canvas
                        .icon(Icon::Refresh, w - 5 * edge / 2, header / 2, 0);
                }
            }
        }
        if books {
            shelf.tabs(self, header, hh - header)?;
            shelf.filters(self, hh, filters_height(&grid) as usize)?;
        } else {
            if genres {
                let (tagged, untagged) = self.genre_counts();
                let summary = match self.language {
                    Language::Kazakh => format!("Жанры бар {tagged}  ·  Жанры жоқ {untagged}"),
                    Language::Russian => format!("С жанром {tagged}   ·   Без жанра {untagged}"),
                    Language::English => format!("Tagged {tagged}   ·   No genre {untagged}"),
                };
                shelf.label(
                    &summary,
                    (60, header, w - 80, hh - header - 3),
                    17,
                    false,
                    Align::Left,
                )?;
            }
            shelf.canvas.fill(20, hh - 2, w - 40, 2, 0);
        }
        let items = self.list_items(&grid);
        let start = selection / items * items;
        for n in 0..items {
            let (y, h) = if panel.has_book_cards() {
                card_row(&grid, items, n, books)
            } else {
                row(n + 1)
            };
            let Some((label, command)) = entries.get(start + n) else {
                if n == 0 {
                    shelf.label(
                        labels.no_entries,
                        (24, y, w - 48, h),
                        22,
                        false,
                        Align::Center,
                    )?;
                }
                break;
            };
            let selected = selection == start + n && (!books || self.book_list.focus.is_none());
            if let Command::Book(i) = command {
                shelf.book(self, panel, i, start + n, (y, h), selected)?;
                continue;
            }
            if selected {
                shelf.canvas.highlight(y, h);
            }
            if panel == Panel::Catalog {
                let kind = self
                    .catalog_icons
                    .get(start + n)
                    .copied()
                    .unwrap_or_default();
                let x = if kind == CatalogIcon::Info { 28 } else { 76 };
                let mut end = w - 28;
                let cy = y + h / 2;
                if !matches!(
                    kind,
                    CatalogIcon::Info
                        | CatalogIcon::Back
                        | CatalogIcon::Delete
                        | CatalogIcon::Download
                ) {
                    shelf.canvas.chevron(w - 34, cy, true, 0);
                    end -= 24;
                }
                match kind {
                    CatalogIcon::Source => {
                        shelf
                            .canvas
                            .action(Command::Catalog(super::CatalogEvent::Open), 44, cy)
                    }
                    CatalogIcon::Manage => {
                        shelf.canvas.action(Command::Open(Panel::Settings), 44, cy)
                    }
                    CatalogIcon::Info => (),
                    _ => {
                        let icon = match kind {
                            CatalogIcon::Add => Icon::Add,
                            CatalogIcon::Search => Icon::Search,
                            CatalogIcon::Follow => Icon::Folder,
                            CatalogIcon::Publication => Icon::Book,
                            CatalogIcon::Download => Icon::Download,
                            CatalogIcon::Back => Icon::Back,
                            CatalogIcon::Wifi => Icon::Wifi,
                            CatalogIcon::Delete => Icon::Trash,
                            CatalogIcon::Edit => Icon::Edit,
                            _ => Icon::Read,
                        };
                        shelf.canvas.icon(icon, 44, cy, 0);
                    }
                }
                let (name, caption) = label.split_once('\n').unwrap_or((&label, ""));
                let second = if caption.is_empty() { 0 } else { 28 };
                let size = if name.chars().count() > 30 { 20 } else { 23 };
                let (_, lines) = shelf.label(
                    name,
                    (x, y + 6, end - x, h - second - 12),
                    size,
                    second > 0,
                    Align::Left,
                )?;
                if second > 0 {
                    let shift = if lines <= 26 && h >= 96 { 9 } else { 0 };
                    shelf.label(
                        caption,
                        (x, y + h - second - 6 - shift, end - x, second),
                        17,
                        false,
                        Align::Left,
                    )?;
                }
                continue;
            }
            let ink = 0;
            let mid = y + h / 2;
            let icon = Icon::for_row(&command);
            let x = if let (Panel::Filter(kind), Command::ApplyFilter(index)) = (panel, &command) {
                shelf.canvas.ring(42, mid, 11, ink);
                if self.filter_selected(kind, *index) {
                    shelf.canvas.ring(42, mid, 5, ink);
                    shelf.canvas.fill(40, mid - 2, 5, 5, ink);
                }
                68
            } else if let Some(icon) = icon {
                shelf.canvas.icon(icon, 45, mid, ink);
                82
            } else {
                28
            };
            let mut end = w - 28;
            if matches!(command, Command::Open(_)) {
                shelf.canvas.chevron(w - 35, mid, true, ink);
                end -= 28;
            }
            let mut text = label.as_str();
            if matches!(
                command,
                Command::Open(Panel::Members(_, _) | Panel::Books | Panel::Errors)
                    | Command::ApplyFilter(_)
            ) && let Some((name, count)) =
                text.strip_suffix(')').and_then(|s| s.rsplit_once(" ("))
            {
                shelf.label(
                    count,
                    (end - 64, y + 10, 64, h - 20),
                    21,
                    true,
                    Align::Right,
                )?;
                end -= 76;
                text = name;
            }
            shelf.label(
                text,
                (x, y + 10, end - x, h - 20),
                if panel == Panel::Library && text.chars().count() <= 18 {
                    25
                } else {
                    23
                },
                false,
                Align::Left,
            )?;
        }
        let (y, h) = row(grid.items + 1);
        let pages = entries.len().div_ceil(items);
        shelf.page_bar(y, h, start, items, entries.len())?;
        if books && pages <= 1 && entries.len() < self.library.entries.len() {
            let found = entries.len();
            let total = self.library.entries.len();
            let summary = match self.language {
                Language::Kazakh => format!("Табылды {found} / {total}"),
                Language::Russian => format!("Найдено {found} из {total}"),
                Language::English => format!("Showing {found} of {total}"),
            };
            shelf.label(&summary, (20, y, w - 40, h), 20, false, Align::Center)?;
        }
        if (books || matches!(panel, Panel::Filter(_) | Panel::Catalog)) && pages > 1 {
            let (top, height) = body(&grid, books);
            let top = top as usize + 8;
            let span = height as usize - 16;
            let thumb = (span / pages).max(16);
            let offset = (span - thumb) * (start / items) / (pages - 1);
            for dy in (0..span).step_by(3) {
                shelf.canvas.fill(w - 5, top + dy, 2, 1, 0);
            }
            shelf.canvas.fill(w - 6, top + offset, 4, thumb, 0);
        }
        if panel == Panel::Library && pages == 2 && self.language != super::Language::English {
            if start == 0 {
                shelf.label(
                    self.language.tr3("Управление", "Manage", "Басқару"),
                    (w - 190, y + 5, 130, h - 10),
                    18,
                    false,
                    Align::Right,
                )?;
            } else {
                shelf.label(
                    self.language.tr3("Разделы", "Sections", "Бөлімдер"),
                    (60, y + 5, 130, h - 10),
                    18,
                    false,
                    Align::Left,
                )?;
            }
        }
        Ok(shelf.canvas.pixels)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Read,
    Back,
    Book,
    Books,
    Clock,
    Author,
    Series,
    Genre,
    Search,
    Folder,
    Errors,
    Refresh,
    Verify,
    Export,
    Trash,
    Add,
    Edit,
    Wifi,
    Download,
    Candle,
    Eye,
    Shield,
    Bell,
    Bag,
    Skull,
    Boot,
    Map,
    Talk,
    Shop,
    Sword,
    Vial,
    Compass,
    Star,
}
impl Icon {
    fn for_row(command: &Command) -> Option<Self> {
        Some(match command {
            Command::Open(Panel::Books) => Self::Books,
            Command::Open(Panel::Recent) => Self::Clock,
            Command::Open(Panel::Groups(Kind::Authors)) => Self::Author,
            Command::Open(Panel::Groups(Kind::Series)) => Self::Series,
            Command::Open(Panel::Groups(Kind::Genres)) => Self::Genre,
            Command::Open(Panel::Search) => Self::Search,
            Command::Open(Panel::Folders | Panel::Folder(_)) => Self::Folder,
            Command::Open(Panel::Errors) => Self::Errors,
            Command::Open(Panel::Delete) => Self::Trash,
            Command::Rescan => Self::Refresh,
            Command::VerifyBooks => Self::Verify,
            Command::ExportInpx => Self::Export,
            _ => return None,
        })
    }
}

impl Canvas {
    pub(super) fn highlight(&mut self, y: usize, h: usize) {
        let w = self.width;
        self.fill(10, y + 13, 6, h - 26, 0);
        self.fill(w - 12, y + 13, 2, h - 26, 0);
        for (i, pad) in [7, 5, 3, 2, 2, 1, 1, 0, 0].into_iter().enumerate() {
            for top in [y + 4 + i, y + h - 5 - i] {
                if i < 2 {
                    self.fill(10 + pad, top, w - 20 - 2 * pad, 1, 0);
                } else {
                    self.fill(10 + pad, top, 6, 1, 0);
                    self.fill(w - 12 - pad, top, 2, 1, 0);
                }
            }
        }
    }
    pub(super) fn icon(&mut self, icon: Icon, cx: usize, cy: usize, ink: u8) {
        // Each path uses the same 32 by 32 grid with a three-pixel stroke.
        let x = cx - 16;
        let y = cy - 16;
        let mut path = |points: &[(i32, i32)]| {
            for pair in points.windows(2) {
                let (a, b) = pair[0];
                let (dx, dy) = (pair[1].0 - a, pair[1].1 - b);
                let steps = dx.abs().max(dy.abs()).max(1);
                for i in 0..=steps {
                    self.fill(
                        x + (a + dx * i / steps) as usize - 1,
                        y + (b + dy * i / steps) as usize - 1,
                        3,
                        3,
                        ink,
                    );
                }
            }
        };
        match icon {
            Icon::Map => {
                path(&[
                    (3, 7),
                    (11, 3),
                    (21, 7),
                    (29, 3),
                    (29, 25),
                    (21, 29),
                    (11, 25),
                    (3, 29),
                    (3, 7),
                ]);
                path(&[(11, 3), (11, 25)]);
                path(&[(21, 7), (21, 29)]);
            }
            Icon::Talk => {
                path(&[
                    (3, 5),
                    (29, 5),
                    (29, 23),
                    (14, 23),
                    (7, 29),
                    (7, 23),
                    (3, 23),
                    (3, 5),
                ]);
                for x in [10, 16, 22] {
                    path(&[(x, 13), (x, 15)]);
                }
            }
            Icon::Shop => {
                path(&[(5, 15), (5, 28), (27, 28), (27, 15)]);
                path(&[
                    (3, 12),
                    (7, 4),
                    (25, 4),
                    (29, 12),
                    (29, 15),
                    (25, 17),
                    (21, 15),
                    (16, 17),
                    (11, 15),
                    (7, 17),
                    (3, 15),
                    (3, 12),
                ]);
                path(&[(3, 12), (29, 12)]);
                path(&[(17, 28), (17, 21), (23, 21), (23, 28)]);
            }
            Icon::Sword => {
                path(&[(10, 17), (22, 5), (29, 3), (27, 10), (15, 22)]);
                path(&[(6, 14), (18, 26)]);
                path(&[(11, 21), (4, 28)]);
                path(&[(3, 26), (6, 29)]);
            }
            Icon::Vial => {
                path(&[(10, 4), (22, 4)]);
                path(&[
                    (13, 5),
                    (13, 12),
                    (5, 21),
                    (5, 26),
                    (8, 29),
                    (24, 29),
                    (27, 26),
                    (27, 21),
                    (19, 12),
                    (19, 5),
                ]);
                path(&[(7, 21), (24, 21)]);
            }
            Icon::Compass => {
                path(&[(9, 23), (13, 13), (23, 9), (19, 19), (9, 23)]);
                path(&[(13, 13), (19, 19)]);
                self.ring(cx, cy, 15, ink);
            }
            Icon::Star => {
                path(&[
                    (16, 2),
                    (20, 11),
                    (30, 12),
                    (23, 19),
                    (25, 29),
                    (16, 24),
                    (7, 29),
                    (9, 19),
                    (2, 12),
                    (12, 11),
                    (16, 2),
                ]);
            }
            Icon::Candle => {
                path(&[(6, 29), (26, 29)]);
                path(&[(10, 29), (10, 15), (22, 15), (22, 29)]);
                path(&[(16, 11), (12, 8), (16, 2), (20, 8), (16, 11)]);
            }
            Icon::Eye => {
                path(&[
                    (2, 16),
                    (9, 9),
                    (16, 7),
                    (23, 9),
                    (30, 16),
                    (23, 23),
                    (16, 25),
                    (9, 23),
                    (2, 16),
                ]);
                self.ring(cx, cy, 4, ink);
            }
            Icon::Shield => {
                path(&[
                    (16, 2),
                    (28, 7),
                    (26, 20),
                    (16, 30),
                    (6, 20),
                    (4, 7),
                    (16, 2),
                ]);
                path(&[(16, 9), (16, 21)]);
                path(&[(11, 14), (21, 14)]);
            }
            Icon::Bell => {
                path(&[
                    (3, 23),
                    (7, 17),
                    (7, 10),
                    (11, 6),
                    (21, 6),
                    (25, 10),
                    (25, 17),
                    (29, 23),
                    (3, 23),
                ]);
                path(&[(13, 27), (16, 29), (19, 27)]);
                path(&[(16, 3), (16, 6)]);
            }
            Icon::Bag => {
                path(&[(12, 10), (12, 5), (20, 5), (20, 10)]);
                path(&[(5, 11), (27, 11), (29, 28), (3, 28), (5, 11)]);
                path(&[(8, 17), (24, 17)]);
            }
            Icon::Skull => {
                path(&[
                    (10, 22),
                    (5, 18),
                    (5, 9),
                    (10, 4),
                    (22, 4),
                    (27, 9),
                    (27, 18),
                    (22, 22),
                    (22, 28),
                    (10, 28),
                    (10, 22),
                ]);
                self.fill(cx - 7, cy - 4, 5, 5, ink);
                self.fill(cx + 2, cy - 4, 5, 5, ink);
                self.fill(cx - 1, cy + 6, 3, 5, ink);
            }
            Icon::Boot => {
                path(&[
                    (6, 4),
                    (20, 4),
                    (19, 16),
                    (28, 20),
                    (29, 27),
                    (5, 27),
                    (6, 4),
                ]);
                path(&[(6, 10), (19, 10)]);
            }
            Icon::Add => {
                path(&[(3, 16), (29, 16)]);
                path(&[(16, 3), (16, 29)]);
            }
            Icon::Edit => {
                path(&[
                    (4, 20),
                    (21, 3),
                    (29, 11),
                    (12, 28),
                    (3, 29),
                    (4, 20),
                    (12, 28),
                ]);
                path(&[(17, 7), (25, 15)]);
            }
            Icon::Download => {
                path(&[(16, 2), (16, 22)]);
                path(&[(7, 13), (16, 22), (25, 13)]);
                path(&[(3, 23), (3, 29), (29, 29), (29, 23)]);
            }
            Icon::Wifi => {
                path(&[(1, 11), (8, 7), (16, 6), (24, 7), (31, 11)]);
                path(&[(6, 17), (11, 14), (16, 13), (21, 14), (26, 17)]);
                path(&[(11, 22), (16, 20), (21, 22)]);
                self.fill(cx - 2, cy + 10, 5, 5, ink);
            }
            Icon::Back => {
                path(&[(15, 6), (5, 16), (15, 26)]);
                path(&[(5, 16), (28, 16)]);
            }
            Icon::Book => {
                path(&[(6, 4), (8, 2), (26, 2), (26, 30), (8, 30), (6, 28), (6, 4)]);
                path(&[(6, 25), (8, 23), (26, 23)]);
            }
            Icon::Read => {
                path(&[
                    (16, 7),
                    (10, 4),
                    (2, 4),
                    (2, 27),
                    (10, 27),
                    (16, 30),
                    (22, 27),
                    (30, 27),
                    (30, 4),
                    (22, 4),
                    (16, 7),
                    (16, 30),
                ]);
            }
            Icon::Books => {
                path(&[(3, 3), (3, 28), (10, 28), (10, 3), (3, 3)]);
                path(&[(16, 3), (16, 28)]);
                path(&[(21, 5), (28, 3), (32, 26), (25, 28), (21, 5)]);
            }
            Icon::Clock => {
                path(&[(16, 8), (16, 17), (22, 21)]);
                self.ring(cx, cy, 14, ink);
            }
            Icon::Author => {
                path(&[
                    (3, 29),
                    (4, 24),
                    (8, 20),
                    (12, 19),
                    (20, 19),
                    (24, 20),
                    (28, 24),
                    (29, 29),
                    (3, 29),
                ]);
                self.ring(cx, cy - 8, 7, ink);
            }
            Icon::Series => {
                for d in [0, 10, 20] {
                    path(&[(3, 3 + d), (29, 3 + d), (29, 9 + d), (3, 9 + d), (3, 3 + d)]);
                }
            }
            Icon::Genre => {
                path(&[(3, 3), (17, 3), (31, 17), (17, 31), (3, 17), (3, 3)]);
                self.ring(cx - 6, cy - 6, 3, ink);
            }
            Icon::Search => {
                path(&[(21, 21), (30, 30)]);
                self.ring(cx - 3, cy - 3, 11, ink);
            }
            Icon::Folder => path(&[
                (2, 5),
                (12, 5),
                (16, 10),
                (30, 10),
                (30, 27),
                (2, 27),
                (2, 5),
            ]),
            Icon::Errors => {
                path(&[(16, 7), (16, 18)]);
                path(&[(16, 23), (16, 24)]);
                self.ring(cx, cy, 14, ink);
            }
            Icon::Refresh => {
                path(&[
                    (2, 12),
                    (6, 6),
                    (12, 3),
                    (20, 3),
                    (26, 6),
                    (30, 13),
                    (30, 5),
                ]);
                path(&[(30, 13), (22, 13)]);
                path(&[
                    (30, 20),
                    (26, 26),
                    (20, 29),
                    (12, 29),
                    (6, 26),
                    (2, 19),
                    (2, 27),
                ]);
                path(&[(2, 19), (10, 19)]);
            }
            Icon::Verify => {
                path(&[(8, 16), (14, 22), (24, 10)]);
                self.ring(cx, cy, 14, ink);
            }
            Icon::Export => {
                path(&[(16, 2), (16, 21), (8, 13)]);
                path(&[(16, 21), (24, 13)]);
                path(&[(3, 20), (3, 29), (29, 29), (29, 20)]);
            }
            Icon::Trash => {
                path(&[(3, 8), (29, 8)]);
                path(&[(12, 7), (12, 3), (20, 3), (20, 7)]);
                path(&[(6, 9), (8, 29), (24, 29), (26, 9)]);
            }
        }
    }
    pub(super) fn ring(&mut self, x: usize, y: usize, r: i32, ink: u8) {
        for dy in -r..=r {
            for dx in -r..=r {
                if ((r - 3).pow(2)..=r * r).contains(&(dx * dx + dy * dy)) {
                    self.fill(
                        (x as i32 + dx) as usize,
                        (y as i32 + dy) as usize,
                        1,
                        1,
                        ink,
                    );
                }
            }
        }
    }
}

fn authors(entry: &LibraryEntry) -> String {
    let meta = &entry.metadata;
    if meta.tags.authors.is_empty() {
        meta.author.clone()
    } else {
        meta.tags.authors.join(", ")
    }
}

fn author_caption(entry: &LibraryEntry, width: usize) -> String {
    let names = &entry.metadata.tags.authors;
    if names.len() > 2
        || (names.len() == 2
            && (names[0].chars().count() + names[1].chars().count() + 2) * 10 > width)
    {
        return format!("{} +{}", names[0], names.len() - 1);
    }
    authors(entry)
}

fn format_name(entry: &LibraryEntry) -> String {
    let ext = entry
        .path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    if ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("fbz") {
        "FB2.ZIP".into()
    } else {
        ext.to_ascii_uppercase()
    }
}

pub(super) fn progress(
    reader: &Reader,
    entry: &LibraryEntry,
    language: Language,
) -> Option<String> {
    let id = &entry.metadata.id;
    if *id == reader.document.metadata.id
        && let Some(percent) = reader.book_progress_percent()
    {
        return Some(super::home::progress_label(reader, percent));
    }
    // A saved locator has no chapter count. Never open another book merely
    // to manufacture a percentage while drawing the shelf.
    let chapter = reader
        .state
        .books
        .get(id)?
        .position
        .chapter
        .saturating_add(1);
    let prefix = if language == Language::Kazakh {
        "Тар."
    } else if language == Language::Russian {
        "Гл."
    } else {
        "Ch."
    };
    Some(format!("{prefix} {chapter}"))
}

pub(super) struct BookDetails {
    book: usize,
    edit_line: Option<usize>,
    lines: Vec<(String, bool)>,
    page: usize,
    per_page: usize,
}

pub(super) struct GenreEditor {
    pub(super) text: String,
    book: usize,
    origin: Panel,
    selected: usize,
    page: usize,
}

impl BookDetails {
    pub(super) fn turn(&mut self, next: bool) -> Effect {
        let old = self.page;
        self.page = if next {
            (old + 1).min(self.lines.len().saturating_sub(1) / self.per_page)
        } else {
            old.saturating_sub(1)
        };
        if self.page == old {
            Effect::Unchanged
        } else {
            Effect::Redraw
        }
    }
}

const INFO_BAR: u32 = 72;
const INFO_LINE: usize = 38;

// Only the explicit details action measures complete fields. Wrapping at a
// separator is preferable, but file names may have no spaces at all.
fn line_end(face: &rustybuzz::ttf_parser::Face<'_>, text: &str, width: u32) -> usize {
    let em = u64::from(face.units_per_em());
    let mut room = em * u64::from(width - 8) / 20;
    let mut split = None;
    for (start, cluster) in text.grapheme_indices(true) {
        let advance: u64 = cluster
            .chars()
            .map(|c| {
                face.glyph_index(c)
                    .and_then(|g| face.glyph_hor_advance(g))
                    .map_or(em, u64::from)
            })
            .sum();
        if advance > room && start > 0 {
            return split.unwrap_or(start);
        }
        room = room.saturating_sub(advance);
        if matches!(cluster, " " | "/" | "-") {
            split = Some(start + cluster.len());
        }
    }
    text.len()
}

impl ReaderUi {
    pub(super) fn show_book_details(&mut self, reader: &Reader, index: usize) -> Result<Effect> {
        let entry = &self.library.entries[index];
        let meta = &entry.metadata;
        let layout = reader.state.layout;
        let language = self.language;
        let mut lines = Vec::new();
        let face = rustybuzz::ttf_parser::Face::parse(
            include_bytes!("../../fonts/DejaVuSansUI-Regular.ttf"),
            0,
        )
        .map_err(|_| crate::Error::Font)?;
        let mut field = |label: &str, value: &str| {
            if value.is_empty() {
                return;
            }
            lines.push((label.to_owned(), true));
            let mut remaining = value.trim();
            while !remaining.is_empty() {
                let end = line_end(&face, remaining, layout.width - 60);
                lines.push((remaining[..end].trim_end().to_owned(), false));
                remaining = remaining[end..].trim_start();
            }
        };
        field(language.tr3("Название", "Title", "Атауы"), &meta.title);
        field(self.language.labels().authors, &authors(entry));
        for series in &meta.tags.series {
            let mut caption = series.name.clone();
            if let Some(n) = &series.number {
                let _ = write!(caption, " · {n}");
            }
            field(language.tr3("Серия", "Series", "Серия"), &caption);
        }
        let genres = shelves::genres(meta, self.language)
            .collect::<Vec<_>>()
            .join(", ");
        field(
            self.language.labels().genres,
            if genres.is_empty() {
                shelves::missing_genre(self.language)
            } else {
                &genres
            },
        );
        if let Some(position) = progress(reader, entry, self.language) {
            field(language.tr3("Прогресс", "Progress", "Оқылды"), &position);
        }
        let filename = entry.path.file_name().unwrap_or_default().to_string_lossy();
        field(language.tr3("Файл", "File", "Файл"), &filename);
        if let Some(folder) = entry.path.parent() {
            let folder = self
                .scan_root
                .as_ref()
                .and_then(|(root, _)| folder.strip_prefix(root).ok())
                .unwrap_or(folder);
            field(
                language.tr3("Папка", "Folder", "Қалта"),
                &folder.to_string_lossy(),
            );
        }
        self.book_list.details = Some(BookDetails {
            book: index,
            edit_line: self.scan_root.as_ref().and_then(|_| {
                lines
                    .iter()
                    .position(|(text, heading)| *heading && text == self.language.labels().genres)
            }),
            lines,
            page: 0,
            per_page: ((layout.height - 2 * INFO_BAR - 16) as usize / INFO_LINE).max(1),
        });
        Ok(Effect::Redraw)
    }

    pub(super) fn tap_book_details(
        &mut self,
        reader: &mut Reader,
        x: u32,
        y: u32,
    ) -> Result<Effect> {
        let layout = reader.state.layout;
        if y < INFO_BAR {
            if x >= layout.width - 160 {
                return self.select(reader);
            }
            return self.back(reader);
        }
        if y >= layout.height - INFO_BAR {
            let info = self.book_list.details.as_mut().unwrap();
            if let Some(page) = jump_page(x, layout.width, info.lines.len().div_ceil(info.per_page))
            {
                info.page = page;
                return Ok(Effect::Redraw);
            }
            return Ok(info.turn(x >= layout.width / 2));
        }
        let info = self.book_list.details.as_ref().unwrap();
        let row = (y - INFO_BAR).saturating_sub(8) as usize / INFO_LINE;
        let line = info.page * info.per_page + row;
        if row < info.per_page && info.edit_line.is_some_and(|i| line == i || line == i + 1) {
            Geometry::new(layout.width, layout.height)?.keyboard()?;
            let meta = &self.library.entries[info.book].metadata;
            self.book_list.genre_editor = Some(GenreEditor {
                text: shelves::genres(meta, self.language)
                    .collect::<Vec<_>>()
                    .join(", "),
                book: info.book,
                origin: self.panel.unwrap(),
                selected: self.selected,
                page: info.page,
            });
            self.book_list.details = None;
            self.panel = Some(Panel::EditGenres);
            self.keyboard = super::keyboard::State::new(self.language);
            self.selected = 0;
            self.error = None;
            return Ok(Effect::Redraw);
        }
        Ok(Effect::Unchanged)
    }

    pub(super) fn finish_genre_edit(&mut self, reader: &Reader, saved: bool) -> Result<Effect> {
        let editor = self.book_list.genre_editor.take().unwrap();
        self.panel = Some(editor.origin);
        self.selected = editor.selected;
        self.error = None;
        if saved {
            self.refresh_genre_selection(editor.book, reader);
            if editor.origin == Panel::Books
                && !matches!(self.rows(reader).get(self.selected), Some((_, Command::Book(book))) if book == editor.book)
            {
                return Ok(Effect::Redraw);
            }
            if editor.origin == Panel::Results {
                self.prepare_shelf(Panel::Results);
                let Some(row) = self.results.iter().position(|i| *i == editor.book) else {
                    self.selected = self.selected.min(self.results.len().saturating_sub(1));
                    return Ok(Effect::Redraw);
                };
                self.selected = row;
            }
        }
        self.show_book_details(reader, editor.book)?;
        let info = self.book_list.details.as_mut().unwrap();
        info.page = editor
            .page
            .min(info.lines.len().saturating_sub(1) / info.per_page);
        Ok(Effect::Redraw)
    }

    pub(super) fn submit_genres(&mut self, reader: &Reader) -> Effect {
        let editor = self.book_list.genre_editor.as_ref().unwrap();
        let meta = &self.library.entries[editor.book].metadata;
        let language = self.language;
        let text = editor.text.trim();
        if text
            == shelves::genres(meta, self.language)
                .collect::<Vec<_>>()
                .join(", ")
        {
            return self
                .finish_genre_edit(reader, false)
                .unwrap_or(Effect::Redraw);
        }
        let mut tags = Vec::new();
        let mut keys = Vec::new();
        for tag in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if !BookTags::label_valid(tag) || tag.contains(':') || !shelves::is_genre(tag) {
                self.show_error(
                    language
                        .tr3(
                            "Проверьте название жанра",
                            "Invalid genre name",
                            "Жанр атауын тексеріңіз",
                        )
                        .into(),
                );
                return Effect::Redraw;
            }
            let key = library_key(tag);
            if keys.contains(&key) {
                continue;
            }
            if tags.len() == BookTags::GENRES {
                self.show_error(
                    language
                        .tr3("До 16 жанров", "Up to 16 genres", "16 жанрға дейін")
                        .into(),
                );
                return Effect::Redraw;
            }
            // Retain FB2 codes for untouched labels in the localized editor.
            let original = meta.tags.genres.iter().find(|g| language.genre(g) == tag);
            tags.push(original.map_or_else(|| tag.to_owned(), Clone::clone));
            keys.push(key);
        }
        if tags.is_empty() && !text.is_empty() {
            self.show_error(
                language
                    .tr3("Укажите жанр", "Enter a genre", "Жанрды енгізіңіз")
                    .into(),
            );
            return Effect::Redraw;
        }
        let (root, _) = self.scan_root.as_ref().unwrap();
        let update =
            self.library
                .set_custom_genres(root, editor.book, (!tags.is_empty()).then_some(tags));
        if let Err(error) = update {
            self.show_error(if language == Language::Kazakh {
                "Жанрлар сақталмады".into()
            } else if language == Language::Russian {
                error
            } else {
                "Cannot save genres".into()
            });
            return Effect::Redraw;
        }
        self.finish_genre_edit(reader, true).unwrap_or_else(|e| {
            self.show_error(self.language.error(e));
            Effect::Redraw
        })
    }
}

impl Shelf<'_> {
    fn details(&mut self, info: &BookDetails, language: Language, height: usize) -> Result<()> {
        let width = self.canvas.width;
        let bar = INFO_BAR as usize;

        self.canvas.icon(Icon::Back, 32, bar / 2, 0);
        self.label(
            language.tr3("О книге", "Book details", "Кітап туралы"),
            (60, 0, width - 230, bar),
            25,
            true,
            Align::Left,
        )?;
        self.label(
            language.tr3("Открыть", "Open", "Ашу"),
            (width - 152, 0, 124, bar),
            21,
            true,
            Align::Center,
        )?;
        self.canvas.frame(width - 160, 12, 140, bar - 24, 0);
        self.canvas.rule(bar - 1);
        let start = info.page * info.per_page;
        for (i, (text, heading)) in info
            .lines
            .iter()
            .skip(start)
            .take(info.per_page)
            .enumerate()
        {
            if info.edit_line == Some(start + i) {
                let y = bar + 8 + INFO_LINE * i;
                self.label(
                    language.tr3("Изменить", "Edit", "Өзгерту"),
                    (width - 174, y + 3, 118, 32),
                    18,
                    true,
                    Align::Right,
                )?;
                self.canvas.chevron(width - 35, y + INFO_LINE / 2, true, 0);
            }
            self.label(
                text,
                (
                    30,
                    bar + 8 + INFO_LINE * i + if *heading { 6 } else { 0 },
                    width - 60,
                    32,
                ),
                if *heading { 17 } else { 20 },
                *heading,
                Align::Left,
            )?;
        }
        self.page_bar(height - bar, bar, start, info.per_page, info.lines.len())
    }
}

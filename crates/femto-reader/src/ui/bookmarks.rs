//! Bookmark names reuse the existing persisted label and source locator.
use super::{Action, Canvas, Command, Effect, Language, Panel, Reader, ReaderUi, Result};
use crate::{controller::CellStyle, layout::Locator, menu::Geometry, state::Bookmark};

fn marks(reader: &Reader) -> &[Bookmark] {
    reader
        .state
        .books
        .get(&reader.document.metadata.id)
        .map_or(&[], |b| b.bookmarks.as_slice())
}

impl ReaderUi {
    pub(super) fn name_action(&self, reader: &Reader) -> &'static str {
        let exists = marks(reader)
            .iter()
            .any(|m| m.location == reader.position());
        match (self.language, exists) {
            (Language::Kazakh, true) => "Бетбелгі атауын өзгерту",
            (Language::Kazakh, false) => "Атаулы бетбелгі",
            (Language::Russian, true) => "Переименовать закладку",
            (Language::Russian, false) => "Закладка с именем",
            (_, true) => "Rename bookmark",
            (_, false) => "New named bookmark",
        }
    }

    pub(super) fn name_bookmark(&mut self, reader: &Reader, at: Locator) -> Result<Effect> {
        let layout = reader.state.layout;
        Geometry::new(layout.width, layout.height)?.keyboard()?;
        self.remember();
        self.bookmark_owner.clone_from(&reader.document.metadata.id);
        self.bookmark_name.clear();
        self.keyboard = super::keyboard::State::new(self.language);
        self.selected = 0;
        self.panel = Some(Panel::BookmarkName(at));
        Ok(Effect::Redraw)
    }

    /// Commit an on-screen keyboard entry, including a simulator Enter key.
    pub fn submit_edit(&mut self, reader: &mut Reader) -> Effect {
        if self.panel == Some(Panel::EditGenres) {
            return self.submit_genres(reader);
        }
        let Some(Panel::BookmarkName(at)) = self.panel else {
            return self.submit_search();
        };
        let name = self.bookmark_name.trim();
        if name.is_empty() || self.bookmark_owner != reader.document.metadata.id {
            self.show_error(if self.language == Language::Kazakh {
                "Атау сақталмады".into()
            } else if self.language == Language::Russian {
                "Не удалось сохранить имя".into()
            } else {
                "Cannot save bookmark name".into()
            });
            return Effect::Redraw;
        }
        let book = reader
            .state
            .books
            .entry(self.bookmark_owner.clone())
            .or_default();
        if let Some(existing) = book.bookmarks.iter_mut().find(|m| m.location == at) {
            existing.label = name.into();
        } else {
            book.bookmarks.push(Bookmark {
                location: at,
                label: name.into(),
            });
        }
        self.bookmark_name.clear();
        self.error = None;
        // Returning to the text triggers the ordinary journal save on Picco.
        self.panel = None;
        Effect::Redraw
    }

    pub(super) fn render_bookmarks(&self, reader: &Reader, levels: u16) -> Result<Vec<u8>> {
        let layout = reader.state.layout;
        let width = layout.width as usize;
        let grid = Geometry::new(layout.width, layout.height)?;
        let mut canvas = Canvas {
            width,
            pixels: vec![255; width * layout.height as usize],
        };
        let cell = |text: &str, w: usize, h: usize, size, bold| {
            reader.render_styled_cell(
                text,
                w as u32,
                h as u32,
                levels,
                CellStyle::Label { size, bold },
            )
        };
        let (entries, selected) = self.menu(reader);
        let start = selected / grid.items * grid.items;
        let top = grid.row(0).1 as usize;
        let labels = self.language.labels();
        let title = format!("{}   ·   {}", labels.bookmarks, marks(reader).len());
        canvas.chevron(26, top / 2, false, 0);
        canvas.blit(
            44,
            0,
            &cell(
                self.error.as_ref().unwrap_or(&title),
                width - 44,
                top,
                24,
                true,
            )?,
            width - 44,
            false,
        );
        canvas.rule(top - 1);
        let ru = self.language == Language::Russian;
        for row in 0..grid.items {
            let Some((label, cmd)) = entries.get(start + row) else {
                break;
            };
            let (y, h) = grid.row(row + 1);
            let (y, h) = (y as usize, h as usize);
            let middle = y + h / 2;
            if let Command::Reader(Action::Bookmark(i)) = cmd {
                let mark = &marks(reader)[i];
                let at = mark.location;
                let context = if self.language == Language::Kazakh {
                    format!(
                        "{}-тарау   ·   {}-абзац",
                        at.chapter.saturating_add(1),
                        at.block.saturating_add(1)
                    )
                } else if ru {
                    format!(
                        "Глава {}   ·   Абзац {}",
                        at.chapter.saturating_add(1),
                        at.block.saturating_add(1)
                    )
                } else {
                    format!(
                        "Chapter {}   ·   Block {}",
                        at.chapter.saturating_add(1),
                        at.block.saturating_add(1)
                    )
                };
                let w = width - 121;
                let short = label.chars().take(96).collect::<String>();
                canvas.blit(42, middle - 36, &cell(&short, w, 40, 20, true)?, w, false);
                canvas.blit(42, middle + 3, &cell(&context, w, 34, 16, false)?, w, false);
                canvas.fill(27, middle - 14, 20, 20, 0);
                for j in 0..8 {
                    canvas.fill(27, middle + 6 + j, 10 - j, 1, 0);
                    canvas.fill(37 + j, middle + 6 + j, 10 - j, 1, 0);
                }
                // The pencil is a separate 80-pixel target.
                for j in 0..17 {
                    canvas.fill(width - 53 + j, middle + 4 - j, 6, 6, 0);
                }
                canvas.fill(width - 55, middle + 13, 26, 2, 0);
            } else {
                let label = if matches!(cmd, Command::Reader(Action::ToggleBookmark)) {
                    let exists = marks(reader)
                        .iter()
                        .any(|m| m.location == reader.position());
                    match (self.language, exists) {
                        (Language::Kazakh, true) => "Бетбелгіні алу",
                        (Language::Kazakh, false) => "Бетбелгі қою",
                        (Language::Russian, true) => "Снять закладку",
                        (Language::Russian, false) => "Поставить закладку",
                        (Language::English, true) => "Remove bookmark",
                        (Language::English, false) => "Add bookmark",
                    }
                } else {
                    &label
                };
                canvas.blit(
                    8,
                    y,
                    &cell(label, width - 64, h, 20, true)?,
                    width - 64,
                    false,
                );
                canvas.chevron(width - 36, middle, true, 0);
            }
            if selected == start + row {
                canvas.frame(10, y + 5, width - 20, h - 10, 0);
                canvas.fill(10, y + 6, 5, h - 12, 0);
            }
        }
        let pages = entries.len().div_ceil(grid.items);
        if pages > 1 {
            let (y, h) = grid.row(grid.rows - 1);
            let (y, h) = (y as usize, h as usize);
            let page = start / grid.items + 1;
            canvas.rule(y);
            canvas.blit(
                width / 2 - 64,
                y,
                &cell(&format!("{page} / {pages}"), 128, h, 20, false)?,
                128,
                false,
            );
            if page > 1 {
                canvas.chevron(30, y + h / 2, false, 0);
            }
            if page < pages {
                canvas.chevron(width - 30, y + h / 2, true, 0);
            }
        }
        Ok(canvas.pixels)
    }
}

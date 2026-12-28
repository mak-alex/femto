//! Transient reading from a remote catalog. Only the current chapter is
//! retained. Its pages use the reader's fonts and layout but never enter
//! the local book's history, highlights, SD index or reading statistics.
use super::{
    Canvas, CatalogEvent, Effect, Panel, Reader, ReaderUi, Result,
    home::{Area, Sheet},
};
use crate::{
    document::{Chapter, DocumentLink},
    layout::{Locator, rasterize_display},
    pagination::{PageCache, PageIndexer},
};
use std::{cell::RefCell, sync::Arc};

pub(super) const FOOTER: u32 = 42;

pub(super) struct Reading {
    chapter: Arc<Chapter>,
    note_text: Vec<String>,
    last: bool,
    adjacent: [bool; 2],
    // The frontend delivers the chapter without access to a Reader. Defer
    // layout until the first redraw, and index further pages on demand.
    cache: RefCell<Option<PageCache>>,
}

/// Advance a transient text surface by at most one page. Footnotes and
/// online chapters each retain their own cursor and compact page index.
pub(super) fn turn_text(pages: &mut PageCache, reader: &Reader, next: bool) -> Result<bool> {
    let current = pages.selected();
    let index = if next {
        if current + 1 == pages.bounds().len() && !pages.extend(&reader.fonts)? {
            return Ok(false);
        }
        current + 1
    } else if current == 0 {
        return Ok(false);
    } else {
        current - 1
    };
    pages.select(index, &reader.fonts)?;
    Ok(true)
}

/// The server counts bytes in the joined chapter. Chapter::online trims
/// each paragraph and skips blank lines, so project the ranges in one pass.
fn attach_notes(
    chapter: &mut Chapter,
    text: &str,
    notes: impl IntoIterator<Item = (usize, usize, String)>,
) -> Vec<String> {
    let mut result = Vec::new();
    let mut notes = notes.into_iter().peekable();
    let mut offset = 0;
    let mut block = 0;
    for row in text.split_inclusive('\n') {
        if notes.peek().is_none() {
            break;
        }
        let line = row.trim();
        let start = offset + row.len() - row.trim_start().len();
        offset += row.len();
        if line.is_empty() {
            continue;
        }
        while let Some((a, b, body)) = notes.next_if(|(a, _, _)| *a < offset) {
            if a < start || b > start + line.len() || a >= b || body.trim().is_empty() {
                continue;
            }
            let Some(marker) = text.get(a..b) else {
                continue;
            };
            let location = |byte| Locator {
                chapter: 0,
                block,
                byte,
            };
            chapter.links.push(DocumentLink {
                noteref: true,
                start: location(a - start),
                end: location(b - start),
                href: String::new(),
                label: marker.into(),
            });
            result.push(body);
        }
        block += 1;
    }
    result
}

impl Reading {
    pub(super) fn with_pages<T>(
        &self,
        reader: &Reader,
        action: impl FnOnce(&mut PageCache) -> Result<T>,
    ) -> Result<T> {
        let mut cache = self.cache.borrow_mut();
        let mut layout = reader.state.layout;
        layout.footer = FOOTER;
        if cache.as_ref().is_none_or(|p| p.config() != layout) {
            let target = cache.as_ref().map_or_else(
                || Locator {
                    block: if self.last {
                        self.chapter.blocks.len()
                    } else {
                        0
                    },
                    ..Locator::default()
                },
                |p| p.page().start,
            );
            let mut job = PageIndexer::from_shared(self.chapter.clone(), layout, target)?.partial();
            while !job.step(&reader.fonts)? {}
            *cache = Some(job.finish()?);
        }
        action(cache.as_mut().unwrap())
    }
}

impl ReaderUi {
    /// Going backwards across a chapter boundary starts on its last page.
    pub fn set_online_chapter(
        &mut self,
        title: &str,
        text: &str,
        adjacent: [bool; 2],
        last: bool,
    ) -> Result<()> {
        self.set_online_chapter_with_notes(title, text, adjacent, last, [])
    }

    /// Notes are supplied in reading order as UTF-8 byte ranges and plain text.
    pub fn set_online_chapter_with_notes(
        &mut self,
        title: &str,
        text: &str,
        adjacent: [bool; 2],
        last: bool,
        notes: impl IntoIterator<Item = (usize, usize, String)>,
    ) -> Result<()> {
        let mut chapter = Chapter::online(text)?;
        let note_text = attach_notes(&mut chapter, text, notes);
        self.set_catalog_view(title, &[])?;
        self.online = Some(Box::new(Reading {
            chapter: Arc::new(chapter),
            note_text,
            adjacent,
            last,
            cache: RefCell::default(),
        }));
        Ok(())
    }

    pub fn is_reading_online(&self) -> bool {
        self.panel == Some(Panel::Catalog) && self.online.is_some()
    }

    pub(super) fn online_note_at(
        &self,
        reader: &Reader,
        x: u32,
        y: u32,
    ) -> Result<Option<(String, String)>> {
        let reading = self.online.as_ref().unwrap();
        if reading.note_text.is_empty() {
            return Ok(None);
        }
        let links = &reading.chapter.links;
        reading.with_pages(reader, |pages| {
            let index = crate::controller::note_hit(pages.page(), x, y, links, pages.config());
            Ok(index.map(|i| (links[i].label.clone(), reading.note_text[i].clone())))
        })
    }

    pub(super) fn turn_online(&mut self, reader: &Reader, next: bool) -> Result<Effect> {
        let reading = self.online.as_ref().unwrap();
        let moved = reading.with_pages(reader, |pages| turn_text(pages, reader, next))?;
        if !moved {
            if !reading.adjacent[usize::from(next)] {
                return Ok(Effect::Unchanged);
            }
            self.catalog_event = Some(CatalogEvent::Chapter(next));
        }
        self.error = None;
        Ok(Effect::Redraw)
    }

    pub(super) fn render_online(&self, reader: &Reader, levels: u16) -> Result<Vec<u8>> {
        let reading = self.online.as_ref().unwrap();
        reading.with_pages(reader, |pages| {
            let config = pages.config();
            let mut pixels = rasterize_display(
                pages.page(),
                &reader.fonts,
                config,
                reader.state.text_raster,
                levels,
                |_| Err(crate::Error::Document("online text".into())),
            )?;
            crate::controller::draw_link_underlines(
                pages.page(),
                &reading.chapter.links,
                config,
                &mut pixels,
            );
            let width = config.width as usize;
            let height = FOOTER as usize;
            let top = config.height as usize - height;
            let mut view = Sheet {
                canvas: Canvas { pixels, width },
                reader,
                levels,
                language: self.language,
            };
            view.canvas.chevron(18, top + height / 2, false, 0);
            let label = self.error.as_deref().unwrap_or(&self.catalog_title);
            let side = if width >= 240 && self.error.is_none() {
                let page = if pages.is_complete() {
                    format!("{}/{}", pages.selected() + 1, pages.bounds().len())
                } else {
                    (pages.selected() + 1).to_string()
                };
                view.label(&page, Area(width - 102, top, 98, height), 16, false, true)?;
                108
            } else {
                6
            };
            view.label(
                label,
                Area(38, top, width - 38 - side, height),
                16,
                true,
                false,
            )?;
            Ok(view.canvas.pixels)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Language;
    use super::*;
    use crate::ui::tests::reader;

    #[test]
    fn inline_notes_use_utf8_offsets_and_stay_inside_the_online_chapter() {
        let mut reader = reader();
        let mut ui = ReaderUi::default();
        ui.set_language(Language::Russian);
        let original = reader.position();
        let text = "\n  Глава вторая.\n\n  Тонкий лёд[7] на пруду.  \n".to_owned()
            + &"Ветер гнал над водой облака. В полдень небо над озером очистилось. ".repeat(28);
        let a = text.find("[7]").unwrap();
        let note =
            "Лёд — вода в твёрдом состоянии. В лучах полуденного солнца она искрилась, как снег.";
        let notes = [
            (a - 1, a + 1, "Invalid UTF-8 boundary".into()),
            (a, a + 3, note.into()),
        ];
        ui.set_online_chapter_with_notes("Глава 2", &text, [true, true], false, notes)
            .unwrap();
        let (x, y) = {
            let reading = ui.online.as_ref().unwrap();
            assert_eq!(reading.note_text, [note]);
            assert_eq!(
                reading.chapter.links[0].start,
                Locator {
                    chapter: 0,
                    block: 1,
                    byte: "Тонкий лёд".len()
                }
            );
            let hit = reading.chapter.links[0].start;
            reading
                .with_pages(&reader, |pages| {
                    let line = pages
                        .page()
                        .lines
                        .iter()
                        .find(|l| l.start.block == hit.block)
                        .unwrap();
                    let glyph = line.glyphs.iter().find(|g| g.cluster == hit.byte).unwrap();
                    Ok((glyph.x as u32 + 2, line.baseline as u32 - 4))
                })
                .unwrap()
        };
        let reading = ui.render(&mut reader, 4).unwrap();
        ui.tap(&mut reader, x, y).unwrap();
        assert!(ui.is_footnote_open() && ui.is_catalog_open());
        let overlay = ui.render(&mut reader, 4).unwrap();
        assert_ne!(reading, overlay);
        assert_eq!(ui.turn(&mut reader, true).unwrap(), Effect::Unchanged);
        ui.edge_back(&mut reader).unwrap();
        assert!(ui.is_reading_online() && !ui.is_footnote_open());
        assert_eq!(reading, ui.render(&mut reader, 4).unwrap());
        assert_eq!(ui.take_catalog_event(), None);
        assert_eq!(reader.position(), original);
    }

    #[test]
    fn online_turns_reuse_the_layout_without_moving_the_local_book() {
        let mut r = reader();
        let mut ui = ReaderUi::default();
        let pos = r.position();
        let text = "Щука нырнула в воду. Далее шёл длинный рассказ.\n\n".repeat(90);
        ui.set_online_chapter("Глава", &text, [true, true], false)
            .unwrap();
        let first = ui.render(&mut r, 4).unwrap();
        assert!(ui.is_reading_online() && ui.catalog_position().is_none());
        assert!(
            !ui.online
                .as_ref()
                .unwrap()
                .cache
                .borrow()
                .as_ref()
                .unwrap()
                .is_complete()
        );
        ui.tap(&mut r, 400, 250).unwrap();
        assert_ne!(first, ui.render(&mut r, 4).unwrap());
        ui.swipe(&mut r, false).unwrap();
        assert_eq!(first, ui.render(&mut r, 4).unwrap());
        ui.turn(&mut r, false).unwrap();
        assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Chapter(false)));
        ui.set_online_chapter("Глава", &text, [false, true], true)
            .unwrap();
        ui.turn(&mut r, true).unwrap();
        assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Chapter(true)));
        assert_eq!(r.position(), pos);
        ui.tap(&mut r, 20, 780).unwrap();
        assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::Back));
        ui.set_catalog_view("Catalog", &[]).unwrap();
        assert!(ui.online.is_none());
    }

    #[test]
    fn short_excerpt_does_not_request_nonexistent_chapters() {
        let mut r = reader();
        let mut ui = ReaderUi::default();
        ui.set_online_chapter("Sample", "Just a line.", [false; 2], false)
            .unwrap();
        assert_eq!(ui.turn(&mut r, true).unwrap(), Effect::Unchanged);
        assert!(ui.take_catalog_event().is_none());
        ui.home(&mut r).unwrap();
        assert!(ui.online.is_none());
    }

    #[test]
    fn address_shortcut_is_specific_to_foliowake() {
        let mut r = reader();
        let mut ui = ReaderUi::default();
        ui.open_foliowake_url("http://");
        for key in ["192.168.", "1", ".", "2", ":17410"] {
            ui.choose(&mut r, key).unwrap();
        }
        assert_eq!(ui.query(), "http://192.168.1.2:17410");
        ui.open_catalog_url("https://");
        assert!(ui.choose(&mut r, ":17410").is_err());
    }
}

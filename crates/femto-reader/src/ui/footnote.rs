//! A local, dismissible reading surface. Its page cache never participates
//! in the book's history, saved position, or the online chapter's cursor.
use super::{
    Canvas, Effect, Panel, Reader, ReaderUi, Result,
    home::{Area, Sheet},
};
use crate::{
    document::Chapter,
    layout::{LayoutConfig, Locator, Page, rasterize_display},
    pagination::{PageCache, PageIndexer},
};
use std::sync::Arc;

const EDGE: usize = 10;
const HEADER: usize = 46;
const FOOTER: usize = 44;
const STROKE: usize = 2;
const ARROW: usize = 10;

pub(super) struct Note {
    area: Area,
    anchor: usize,
    below: bool,
    marker: String,
    pages: PageCache,
}

impl Note {
    fn multi(&self) -> bool {
        !self.pages.is_complete() || self.pages.bounds().len() > 1
    }

    fn footer(&self) -> usize {
        if self.multi() { FOOTER } else { 0 }
    }

    fn has_next(&self) -> bool {
        !self.pages.is_complete() || self.pages.selected() + 1 < self.pages.bounds().len()
    }

    /// Place the note on the side with most space, leaving the reference
    /// visible even close to the center of the screen. Short notes collapse
    /// to their content and never show a pager.
    fn new(reader: &Reader, x: u32, y: u32, marker: &str, text: &str) -> Result<Self> {
        let layout = reader.state.layout;
        let (w, h) = (layout.width as usize, layout.height as usize);
        if w < 180 || h < 210 {
            return Err(crate::Error::Layout("footnote viewport too small"));
        }
        let (x, y) = (x as usize, y as usize);
        let below = y < h / 2;
        let gap = (layout.font_size * 1.5).ceil().clamp(26., 122.) as usize + ARROW;
        let width = w - EDGE * 2;
        let available = if below { h - y } else { y };
        let max_body = available
            .saturating_sub(gap + HEADER + FOOTER + EDGE + STROKE)
            .clamp(80, h / 2);
        let margin = 14.min(max_body / 8);
        let line_height = layout.line_height.clamp(1.2, 1.5);
        let size = layout
            .font_size
            .clamp(18., 34.)
            .min((max_body - 2 * margin) as f32 / (3.01 * line_height));
        let config = LayoutConfig {
            width: (width - 2 * STROKE) as u32,
            height: max_body as u32,
            margin: margin as u32,
            font_size: size,
            line_height,
            footer: 0,
            ..layout
        };
        let chapter = Arc::new(Chapter::online(text)?);
        let mut job = PageIndexer::from_shared(chapter, config, Locator::default())?.partial();
        while !job.step(&reader.fonts)? {}
        let pages = job.finish()?;
        let mut height = HEADER + STROKE;
        if pages.is_complete() && pages.bounds().len() == 1 {
            let last = pages
                .page()
                .lines
                .last()
                .ok_or(crate::Error::Layout("empty footnote"))?;
            let end = (last.baseline + last.descent.abs().max(size * 0.3)).ceil() as usize;
            height += (end + margin).min(max_body);
        } else {
            height += max_body + FOOTER;
        }
        let top = if below {
            (y + gap).min(h - height - EDGE)
        } else {
            y.saturating_sub(gap + height).max(EDGE)
        };
        Ok(Self {
            area: Area(EDGE, top, width, height),
            anchor: x.clamp(EDGE + 22, w - EDGE - 22),
            below,
            marker: marker.trim().chars().take(32).collect(),
            pages,
        })
    }
}

impl ReaderUi {
    pub fn is_footnote_open(&self) -> bool {
        self.panel == Some(Panel::Footnote)
    }

    pub(super) fn show_footnote(
        &mut self,
        reader: &Reader,
        x: u32,
        y: u32,
        marker: &str,
        text: &str,
    ) -> Result<Effect> {
        let note = Note::new(reader, x, y, marker, text)?;
        self.footnote = Some(Box::new(note));
        self.panel = Some(Panel::Footnote);
        Ok(Effect::Redraw)
    }

    pub(super) fn tap_footnote(
        &mut self,
        reader: &mut Reader,
        x: usize,
        y: usize,
    ) -> Result<Effect> {
        let note = self.footnote.as_ref().expect("footnote panel");
        let Area(left, top, width, _) = note.area;
        if !note.area.contains(x, y) || (y < top + HEADER && x + 62 >= left + width) {
            return self.back(reader);
        }
        if y < top + HEADER || !note.multi() {
            return Ok(Effect::Unchanged);
        }
        self.turn_footnote(reader, x >= left + width / 2)
    }

    pub(super) fn turn_footnote(&mut self, reader: &Reader, next: bool) -> Result<Effect> {
        let pages = &mut self.footnote.as_mut().expect("footnote panel").pages;
        Ok(if super::online::turn_text(pages, reader, next)? {
            Effect::Redraw
        } else {
            Effect::Unchanged
        })
    }

    pub(super) fn draw_footnote(
        &self,
        reader: &Reader,
        levels: u16,
        pixels: Vec<u8>,
    ) -> Result<Vec<u8>> {
        let note = self.footnote.as_ref().expect("footnote panel");
        let Area(x, y, w, h) = note.area;
        let mut view = Sheet {
            canvas: Canvas {
                pixels,
                width: reader.state.layout.width as usize,
            },
            reader,
            levels,
            language: self.language,
        };
        let mut config = note.pages.config();
        let body_height = h - HEADER - note.footer() - STROKE;
        // A short note needs a smaller scratch raster. Layout requires
        // a minimum of three lines even for a one-line document.
        let minimum =
            (3.0 * config.font_size * config.line_height).ceil() as u32 + config.margin * 2;
        config.height = (body_height as u32).max(minimum).max(80).min(config.height);
        let body = rasterize_display(
            note.pages.page(),
            &reader.fonts,
            config,
            reader.state.text_raster,
            levels,
            |_| Err(crate::Error::Layout("footnote text")),
        )?;
        let canvas = &mut view.canvas;
        // Clear complete lines wherever the edge cuts through a glyph. Leave
        // the original page and its cached raster intact for instant dismissal.
        let clearance = |page: &Page| {
            let top = y - 4;
            let bottom = y + h + 4;
            let mut first = top;
            let mut last = bottom;
            for line in &page.lines {
                let start = (line.baseline - line.ascent).floor() as usize;
                let end = (line.baseline + line.descent).ceil() as usize;
                if start < bottom && end > top {
                    first = first.min(start.saturating_sub(1));
                    last = last.max(end + 1);
                }
            }
            (first, last)
        };
        let (first, last) = if let Some(online) = &self.online {
            online.with_pages(reader, |pages| Ok(clearance(pages.page())))?
        } else {
            clearance(reader.page())
        };
        canvas.fill(0, first, canvas.width, last - first, 255);
        let length = body_height * config.width as usize;
        canvas.blit(
            x + STROKE,
            y + HEADER,
            &body[..length],
            config.width as usize,
            false,
        );
        canvas.border(note.area, 10, STROKE);
        for dy in 0..=ARROW {
            let row = if note.below {
                y + 1 - dy
            } else {
                y + h - 2 + dy
            };
            let dx = ARROW - dy;
            if dy >= STROKE {
                canvas.fill(note.anchor - dx - 2, row, 2 * dx + 5, 1, 255);
            }
            canvas.fill(note.anchor - dx, row, 2 * dx + 1, 1, 0);
            if dx > 2 {
                canvas.fill(note.anchor - dx + 2, row, 2 * dx - 3, 1, 255);
            }
        }
        let inset = config.margin as usize + STROKE;
        canvas.fill(x + inset, y + HEADER - 1, w - inset * 2, 1, 0);
        for i in 0..17 {
            let cx = x + w - 27 - 9;
            let cy = y + HEADER / 2 - 8;
            canvas.fill(cx + i, cy + i, 3, 1, 0);
            canvas.fill(cx + 16 - i, cy + i, 3, 1, 0);
        }
        let label = view.local("Сноска", "Footnote", "Түсіндірме");
        let title = if note.marker.is_empty() || note.marker.chars().count() > 14 {
            label.to_owned()
        } else {
            format!("{label}  {}", note.marker)
        };
        view.label(
            &title,
            Area(x + inset, y + 4, w - inset - 58, HEADER - 8),
            21,
            true,
            false,
        )?;
        if note.multi() {
            let top = y + h - FOOTER - STROKE;
            let mid = top + FOOTER / 2;
            let index = note.pages.selected();
            let counter = if note.pages.is_complete() {
                format!("{} / {}", index + 1, note.pages.bounds().len())
            } else {
                format!("{} {}", view.local("Стр.", "Page", "Бет"), index + 1)
            };
            view.label(&counter, Area(x + 32, top, w - 64, FOOTER), 17, false, true)?;
            if index > 0 {
                view.canvas.chevron(x + inset + 4, mid, false, 0);
                if w >= 344 {
                    view.label(
                        view.local("Назад", "Previous", "Артқа"),
                        Area(x + inset + 22, top, 94, FOOTER),
                        17,
                        true,
                        false,
                    )?;
                }
            }
            if note.has_next() {
                view.canvas.chevron(x + w - inset - 4, mid, true, 0);
                if w >= 344 {
                    view.label(
                        view.local("Далее", "Next", "Келесі"),
                        Area(x + w - inset - 92, top, 76, FOOTER),
                        17,
                        true,
                        true,
                    )?;
                }
            }
            view.canvas.fill(x + inset, top, w - 2 * inset, 1, 0);
        }
        Ok(view.canvas.pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Language;
    use super::*;
    use crate::{controller::Action, ui::tests::reader};

    #[test]
    fn short_note_clears_without_turning_or_bookmarking_the_page() {
        let mut reader = reader();
        let mut ui = ReaderUi::default();
        ui.set_language(Language::Russian);
        ui.set_sleep_available(true);
        let before = ui.render(&mut reader, 4).unwrap();
        let start = reader.position();
        for (i, (x, y)) in [(36, 20), (78, 580), (8, 780), (472, 390), (244, 410)]
            .into_iter()
            .enumerate()
        {
            ui.show_footnote(&reader, x, y, "[12]", "Рассвет — начало утра.")
                .unwrap();
            let note = ui.footnote.as_ref().unwrap();
            let Area(left, top, w, h) = note.area;
            assert!(!note.multi() && h < 180);
            assert!(!note.area.contains(x as usize, y as usize));
            let pixels = ui.render(&mut reader, 4).unwrap();
            assert_ne!(pixels, before);
            // Opaque label backgrounds must not erase the outline or rule.
            for row in [top, top + HEADER - 1] {
                for column in left + 16..left + w - 16 {
                    if row != top || !note.below || column.abs_diff(note.anchor) > ARROW {
                        assert_eq!(pixels[row * 480 + column], 0);
                    }
                }
            }
            let a = y as usize * 480;
            assert_eq!(&pixels[a..a + 480], &before[a..a + 480]);
            assert_eq!(ui.turn(&mut reader, true).unwrap(), Effect::Unchanged);
            assert_eq!(ui.resize(&reader, 2.).unwrap(), Effect::Unchanged);
            let effect = match i {
                0 => ui.tap(&mut reader, (left + w - 24) as u32, (top + 22) as u32),
                1 => ui.tap(&mut reader, 479, 1),
                2 => ui.edge_back(&mut reader),
                3 => ui.power(&mut reader),
                _ => ui.select(&mut reader),
            };
            assert_eq!(effect.unwrap(), Effect::Redraw);
            assert!(!ui.is_open() && !ui.take_sleep_request());
            assert_eq!(reader.position(), start);
            assert_eq!(ui.render(&mut reader, 4).unwrap(), before);
        }
    }

    #[test]
    fn long_notes_paginate_lazily_and_never_leak_turns_into_the_book() {
        for (width, height) in [(480, 800), (800, 480), (803, 483)] {
            let mut reader = reader();
            let config = LayoutConfig {
                width,
                height,
                ..reader.state.layout
            };
            reader.dispatch(Action::Reflow(config)).unwrap();
            let mut ui = ReaderUi::default();
            let original = ui.render(&mut reader, 2).unwrap();
            let start = reader.position();
            let text = (1..=24)
                .map(|i| format!("Примечание {i}. Это продолжение длинной сноски.\n"))
                .collect::<String>();
            ui.show_footnote(&reader, width - 6, height / 2, "†", &text)
                .unwrap();
            assert!(ui.turns_pages());
            let note = ui.footnote.as_ref().unwrap();
            assert!(note.multi() && !note.pages.is_complete());
            let Area(x, y, w, h) = note.area;
            let first = ui.render(&mut reader, 2).unwrap();
            assert!(first.iter().all(|&p| matches!(p, 0 | 255)));
            let rule = (y + h - FOOTER - STROKE) * width as usize + x;
            assert!(first[rule + 16..rule + w - 16].iter().all(|p| *p == 0));
            assert_eq!(ui.turn(&mut reader, false).unwrap(), Effect::Unchanged);
            ui.tap(&mut reader, (x + w - 26) as u32, (y + h - 24) as u32)
                .unwrap();
            assert_ne!(first, ui.render(&mut reader, 2).unwrap());
            ui.swipe(&mut reader, false).unwrap();
            assert_eq!(first, ui.render(&mut reader, 2).unwrap());
            let mut count = 1;
            while ui.turn(&mut reader, true).unwrap() != Effect::Unchanged {
                count += 1;
                assert!(count < 100);
            }
            assert!(count > 2);
            assert!(ui.is_footnote_open());
            assert!(!ui.is_navigating() && !reader.has_back_history());
            ui.back(&mut reader).unwrap();
            assert_eq!(reader.position(), start);
            assert_eq!(ui.render(&mut reader, 2).unwrap(), original);
        }
    }
}

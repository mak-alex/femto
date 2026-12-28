//! Portrait text controls. The same six choices drive taps, buttons and
//! swipes. The top sample uses the book face and its actual raster settings.
use super::{Canvas, Command, Control, Language, Panel, Reader, ReaderUi, Result, Setting};
use crate::{
    controller::CellStyle,
    layout::{LayoutConfig, Line},
    state::BookTypography,
};
use unicode_segmentation::UnicodeSegmentation;

pub(super) const HEADER: u32 = 60;
const ROWS: usize = 6;

/// Lines retain the source text without generated hyphens. A gap in their
/// byte offsets represents whitespace trimmed during line breaking.
fn preview_text(lines: &[Line], language: &str, ui_language: Language) -> (String, &'static str) {
    const LIMIT: usize = 320;
    let mut text = String::with_capacity(LIMIT);
    let mut end = None;
    'page: for line in lines {
        let mut space = end.is_some_and(|pos| pos != (line.start.block, line.start.byte));
        for cluster in line.text.graphemes(true) {
            if cluster.trim().is_empty() {
                space = true;
                continue;
            }
            let separate = space && !text.is_empty();
            if text.len() + cluster.len() + usize::from(separate) > LIMIT {
                break 'page;
            }
            if separate {
                text.push(' ');
            }
            text.push_str(cluster);
            space = false;
        }
        end = Some((line.start.block, line.start.byte + line.text.len()));
    }
    if text.is_empty() {
        return if ui_language == Language::Kazakh {
            (
                "Өзен үстіне тұман түсті. Көпірдегі шамдар әлі жанып тұр.".into(),
                "kk",
            )
        } else if ui_language == Language::Russian {
            (
                "Над рекой плыл туман. На мосту ещё горели фонари.".into(),
                "ru",
            )
        } else {
            (
                "A mist drifted over the river. The lights on the bridge were still on.".into(),
                "en",
            )
        };
    }
    // A page can start halfway through a word carried over from the previous page.
    if lines[0].start.byte > 0
        && let Some((next, _)) = text.split_sentence_bound_indices().nth(1)
        && text[next..].chars().nth(39).is_some()
    {
        text.drain(..next);
    }
    // Keep the book's hyphenation language in the menu cell cache key.
    let primary = language.split(['-', '_']).next().unwrap_or_default();
    let lang = [
        "ru", "rus", "kk", "kaz", "en", "de", "fr", "es", "it", "nl", "pt",
    ]
    .into_iter()
    .find(|code| primary.eq_ignore_ascii_case(code))
    .unwrap_or("und");
    (text, lang)
}

pub(super) struct Sheet {
    start: u32,
    footer: u32,
}

impl Sheet {
    fn edge(&self, i: usize) -> usize {
        self.start as usize + i * (self.footer - self.start) as usize / ROWS
    }

    pub(super) fn row_at(&self, y: u32) -> Option<usize> {
        if y < HEADER {
            Some(0)
        } else if y < self.start {
            None
        } else {
            Some(
                (1..=ROWS)
                    .find(|&i| (y as usize) < self.edge(i))
                    .unwrap_or(ROWS + 1),
            )
        }
    }
}

struct Painter<'a> {
    canvas: Canvas,
    reader: &'a Reader,
    levels: u16,
}

impl Painter<'_> {
    fn label(
        &mut self,
        text: &str,
        rect: (usize, usize, usize, usize),
        size: u32,
        bold: bool,
        centered: bool,
    ) -> Result<()> {
        let (x, y, width, height) = rect;
        let cell = self.reader.render_styled_cell(
            text,
            width as u32,
            height as u32,
            self.levels,
            CellStyle::Label { size, bold },
        )?;
        if !centered {
            self.canvas.blit(x, y, &cell, width, false);
            return Ok(());
        }
        let mut left = width;
        let mut right = 0;
        for row in cell.chunks_exact(width) {
            if let Some(first) = row.iter().position(|&v| v != 255) {
                left = left.min(first);
                right = right.max(row.iter().rposition(|&v| v != 255).unwrap() + 1);
            }
        }
        if left < right {
            let offset = x + (width - (right - left)) / 2;
            for (i, row) in cell.chunks_exact(width).enumerate() {
                let begin = (y + i) * self.canvas.width + offset;
                self.canvas.pixels[begin..][..right - left].copy_from_slice(&row[left..right]);
            }
        }
        Ok(())
    }

    fn track(&mut self, y: usize, pos: usize, count: usize) {
        let width = self.canvas.width;
        let mid = |i: usize| ((2 * i + 1) * width / (2 * count)).clamp(30, width - 30);
        self.canvas
            .fill(mid(0), y - 1, mid(count - 1) - mid(0), 2, 0);
        for i in 0..count {
            let x = mid(i);
            if i == pos {
                self.canvas.fill(x - 11, y - 9, 23, 19, 255);
                self.canvas.ring(x, y, 10, 0);
                self.canvas.ring(x, y, 4, 0);
                self.canvas.fill(x - 1, y - 1, 3, 3, 0);
            } else {
                self.canvas.fill(x - 1, y - 5, 3, 11, 0);
            }
        }
    }
}

impl ReaderUi {
    pub(super) fn type_sheet(&self, layout: LayoutConfig) -> Option<Sheet> {
        if !matches!(self.panel, Some(Panel::Typography | Panel::Fonts))
            || !(480..=2048).contains(&layout.width)
            || !(640..=2048).contains(&layout.height)
        {
            return None;
        }
        Some(Sheet {
            start: (layout.height * 18 / 100).clamp(140, 248),
            footer: layout.height - 80,
        })
    }

    pub(super) fn render_type_sheet(
        &self,
        reader: &Reader,
        levels: u16,
        sheet: Sheet,
    ) -> Result<Vec<u8>> {
        let layout = reader.state.layout;
        let (w, h) = (layout.width as usize, layout.height as usize);
        let mut out = Painter {
            canvas: Canvas {
                width: w,
                pixels: vec![255; w * h],
            },
            reader,
            levels,
        };
        let labels = self.language.labels();
        let ru = self.language == Language::Russian;
        let fonts = self.panel == Some(Panel::Fonts);
        let title = if fonts {
            labels.font
        } else {
            labels.typography
        };
        let head = HEADER as usize;
        out.canvas.chevron(24, head / 2, false, 0);
        out.label(
            self.error.as_deref().unwrap_or(title),
            (30, 0, w - 146, head),
            24,
            true,
            false,
        )?;
        out.label(
            self.language.labels().done,
            (w - 116, 0, 116, head),
            19,
            true,
            true,
        )?;
        out.canvas.rule(head);
        let (text, lang) = preview_text(
            &reader.page().lines,
            &reader.document.metadata.language,
            self.language,
        );
        let mut sample = BookTypography::current(&reader.state);
        sample.margin = sample.margin.min(64);
        let preview = reader.render_styled_cell(
            &text,
            layout.width,
            sheet.start - HEADER - 2,
            levels,
            CellStyle::BookLabel(sample, lang),
        )?;
        out.canvas.blit(0, head + 1, &preview, w, false);
        out.canvas.rule(sheet.start as usize - 1);

        let (entries, selection) = self.menu(reader);
        let page = selection / ROWS;
        for row in 0..ROWS {
            let index = page * ROWS + row;
            let Some((text, command)) = entries.get(index) else {
                break;
            };
            let top = sheet.edge(row);
            let height = sheet.edge(row + 1) - top;
            let active = selection == index;
            match self.control(reader, &command) {
                Control::Slider {
                    position,
                    positions,
                } => {
                    let mut name = text.as_str();
                    let mut value = "";
                    if let Some((label, n)) = text.rsplit_once(' ') {
                        name = label;
                        value = n;
                    }
                    let units =
                        if matches!(command, Command::Step(Setting::TextSize | Setting::Margin)) {
                            " px"
                        } else {
                            ""
                        };
                    let line = height - 32;
                    out.label(name, (10, top + 4, w - 122, line - 4), 21, active, false)?;
                    out.label(
                        &format!("{value}{units}"),
                        (w - 118, top + 4, 106, line - 4),
                        19,
                        true,
                        true,
                    )?;
                    out.track(top + height - 25, position, positions);
                }
                Control::Toggle(on) => {
                    out.label(&text, (10, top, w - 110, height), 21, active, false)?;
                    out.canvas.toggle(w - 86, top + height / 2 - 14, on, 0);
                }
                _ => {
                    let chosen = fonts && text.starts_with("> ");
                    let name = if chosen { &text[2..] } else { &text };
                    let next = matches!(command, Command::Open(_) | Command::Hyphenation);
                    let width = if next || fonts { w - 72 } else { w - 20 };
                    out.label(name, (10, top, width, height), 21, active, false)?;
                    if next {
                        out.canvas.chevron(w - 36, top + height / 2, true, 0);
                    } else if fonts {
                        out.canvas.ring(w - 36, top + height / 2, 11, 0);
                        if chosen {
                            out.canvas.ring(w - 36, top + height / 2, 5, 0);
                        }
                    }
                }
            }
            if active {
                out.canvas.highlight(top, height);
            }
        }
        let pages = entries.len().div_ceil(ROWS);
        let y = sheet.footer as usize;
        if pages > 1 {
            out.canvas.rule(y);
            if fonts {
                out.label(
                    &format!("{} / {pages}", page + 1),
                    (0, y, w, h - y),
                    20,
                    false,
                    true,
                )?;
                if page > 0 {
                    out.canvas.chevron(28, y + 40, false, 0);
                }
                if page + 1 < pages {
                    out.canvas.chevron(w - 28, y + 40, true, 0);
                }
            } else {
                let names = if self.language == Language::Kazakh {
                    ["Негізгі", "Қосымша"]
                } else if ru {
                    ["Основные", "Дополнительно"]
                } else {
                    ["Basic", "Advanced"]
                };
                for (i, name) in names.into_iter().enumerate() {
                    let x = i * w / 2;
                    out.label(name, (x, y + 2, w / 2, h - y - 4), 21, i == page, true)?;
                    if i == page {
                        out.canvas.fill(x + 18, y, w / 2 - 36, 5, 0);
                    }
                }
            }
        }
        Ok(out.canvas.pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        document::Document,
        layout::{Font, Fonts},
    };

    fn book(text: &str) -> Reader {
        Reader::new(
            Document::from_text("Зима", text).unwrap(),
            Fonts::new(
                Font::from_bytes(
                    include_bytes!("../../../../tests/fixtures/DejaVuSerif.ttf").to_vec(),
                )
                .unwrap(),
            ),
            Default::default(),
        )
        .unwrap()
    }

    #[test]
    fn preview_rejoins_words_and_keeps_source_punctuation() {
        let text = "— Смотри-ка, «достопримечательность»! А вот и снег…";
        let reader = book(text);
        assert!(reader.page().lines.len() > 1);
        let (shown, lang) = preview_text(&reader.page().lines, "ru-RU", Language::English);
        assert_eq!(lang, "ru");
        assert_eq!(shown, text);
        let reader = book(&"я́".repeat(256));
        let (shown, _) = preview_text(&reader.page().lines, "ru", Language::Russian);
        assert_eq!(shown, "я́".repeat(80));
    }

    #[test]
    fn preview_skips_a_page_break_inside_a_word_then_rejoins_the_next_word() {
        let sentence = "Я увидел достопримечательность, освещённую яркими лучами солнца.";
        // Leave one line on the first page of the default 480 × 800 layout.
        let mut reader = book(&format!(
            "{}Потом в городе наконец приблизился полдень. {sentence}",
            "Строка\n".repeat(22)
        ));
        assert!(reader.page().lines.last().unwrap().hyphenated);
        reader.dispatch(crate::controller::Action::Next).unwrap();
        let lines = &reader.page().lines;
        assert!(lines[0].text.starts_with("зился полдень."));
        assert!(lines[0].hyphenated && lines[0].text.ends_with("досто"));
        assert_eq!(preview_text(lines, "ru", Language::Russian).0, sentence);
    }

    #[test]
    fn image_pages_use_the_interface_language() {
        assert!(
            preview_text(&[], "en", Language::Russian)
                .0
                .starts_with("Над рекой")
        );
        assert!(
            preview_text(&[], "ru", Language::English)
                .0
                .starts_with("A mist")
        );
    }

    #[test]
    fn russian_sample_changes_with_text_size_and_done_resumes_in_place() {
        let mut reader = book("Выпал снег.");
        let mut ui = ReaderUi::default();
        ui.set_language(Language::Russian);
        ui.choose(&mut reader, "Оформление текста").unwrap();
        let original = reader.position();
        let before = ui.render(&mut reader, 4).unwrap();
        let expected = reader
            .render_styled_cell(
                "Выпал снег.",
                480,
                82,
                4,
                CellStyle::BookLabel(BookTypography::current(&reader.state), "ru"),
            )
            .unwrap();
        assert!(before[61 * 480..143 * 480] == expected);
        ui.tap(&mut reader, 290, 180).unwrap();
        while ui.is_reflowing() {
            ui.poll_reflow(&mut reader);
        }
        let after = ui.render(&mut reader, 4).unwrap();
        assert_eq!(reader.state.layout.font_size, 28.0);
        let sample = 60 * 480..143 * 480;
        assert!(before[sample.clone()] != after[sample]);
        ui.tap(&mut reader, 425, 30).unwrap();
        assert!(!ui.is_open());
        assert_eq!(reader.position(), original);
    }
}

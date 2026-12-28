//! The normal keyboard edits the tail of a short query. Workshop prose
//! needs an insertion point and a visible source while translating.
use super::*;
use unicode_segmentation::UnicodeSegmentation;

impl Studio {
    pub(in crate::ui) fn place_caret(&mut self, pos: usize) {
        self.caret = pos;
    }
    pub(in crate::ui) fn insert_char(&mut self, c: char) {
        self.text.insert(self.caret, c);
        self.caret += c.len_utf8();
    }

    pub(in crate::ui) fn erase_char(&mut self) -> bool {
        let end = self.caret;
        if end == 0 {
            return false;
        }
        self.move_caret(false, false);
        self.text.replace_range(self.caret..end, "");
        true
    }

    pub(in crate::ui) fn move_caret(&mut self, forward: bool, jump: bool) {
        self.caret = match (forward, jump) {
            (true, true) => self.text.len(),
            (false, true) => 0,
            (true, false) => self.text[self.caret..]
                .graphemes(true)
                .next()
                .map_or(self.caret, |g| self.caret + g.len()),
            (false, false) => self.text[..self.caret]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
        };
    }

    pub(in crate::ui) fn input_view<'a>(
        &'a self,
        error: Option<&'a str>,
        area: Area,
    ) -> InputView<'a> {
        let Area(x, y, w, h) = area;
        let size = if h < 140 { 14 } else { 17 };
        let info = super::super::games::wrap_game_text(
            error.unwrap_or(&self.context),
            w - 44,
            size,
            false,
        );
        let n = info.len().min(h.saturating_sub(54) / (size + 5));
        let info_h = (h / 3).max(n * (size + 5) + 4);
        let field = Area(x + 10, y + info_h, w - 20, h - info_h - 6);

        // Keep spaces at breaks for stable caret offsets. Wrap on words
        // where possible and never split a grapheme.
        let face = ui_face();
        let units = face.units_per_em() as usize;
        let limit = (w - 76) * units / FONT;
        let mut lines = Vec::new();
        let mut start = 0;
        loop {
            lines.push(start);
            let mut split = 0;
            let mut used = 0;
            let mut end = self.text.len();
            for (i, g) in self.text[start..].grapheme_indices(true) {
                used += advance(&face, g);
                if i > 0 && used > limit {
                    end = start + if split > 0 { split } else { i };
                    break;
                }
                if g.trim().is_empty() {
                    split = i + g.len();
                }
            }
            if end == self.text.len() {
                break;
            }
            start = end;
        }
        let current = lines.partition_point(|&i| i <= self.caret) - 1;
        let count = ((field.3 - 8) / LINE).max(1).min(lines.len());
        let first = current.saturating_sub(count / 2).min(lines.len() - count);
        lines.push(self.text.len());
        InputView {
            area,
            field,
            info: info.into_iter().take(n).collect(),
            size,
            lines: lines[first..=first + count].to_vec(),
            text: &self.text,
            caret: self.caret,
            active: current - first,
        }
    }
}

const FONT: usize = 21;
const LINE: usize = 29;
type Face = rustybuzz::ttf_parser::Face<'static>;
fn ui_face() -> Face {
    Face::parse(include_bytes!("../../../fonts/DejaVuSansUI-Regular.ttf"), 0).expect("UI font")
}
fn advance(face: &Face, text: &str) -> usize {
    text.chars()
        .map(|c| {
            face.glyph_index(c)
                .and_then(|id| face.glyph_hor_advance(id))
                .unwrap_or(face.units_per_em()) as usize
        })
        .sum()
}

pub(in crate::ui) struct InputView<'a> {
    area: Area,
    field: Area,
    info: Vec<&'a str>,
    size: usize,
    lines: Vec<usize>,
    text: &'a str,
    caret: usize,
    active: usize,
}

impl InputView<'_> {
    fn top(&self) -> usize {
        self.field.1 + (self.field.3 - (self.lines.len() - 1) * LINE) / 2
    }
    pub(in crate::ui) fn hit(&self, x: usize, y: usize) -> Option<usize> {
        if !self.field.contains(x, y) {
            return None;
        }
        let row = (y.saturating_sub(self.top()) / LINE).min(self.lines.len() - 2);
        let (start, end) = (self.lines[row], self.lines[row + 1]);
        let face = ui_face();
        let target = x.saturating_sub(self.field.0 + 16) * face.units_per_em() as usize / FONT;
        let mut used = 0;
        for (i, g) in self.text[start..end].grapheme_indices(true) {
            let width = advance(&face, g);
            if used + width / 2 > target {
                return Some(start + i);
            }
            used += width;
        }
        Some(end)
    }
    pub(in crate::ui) fn draw(&self, view: &mut Sheet<'_>) -> Result<()> {
        let Area(x, y, w, h) = self.field;
        let line = self.size + 5;
        let top = self.area.1 + (y - self.area.1 - self.info.len() * line) / 2;
        for (i, text) in self.info.iter().enumerate() {
            view.label(
                text,
                Area(x + 12, top + i * line, w - 24, line),
                self.size as u32,
                false,
                false,
            )?;
        }
        view.canvas.border(self.field, 10, 2);
        for (i, pair) in self.lines.windows(2).enumerate() {
            let start = pair[0];
            let text = &self.text[start..pair[1]];
            let top = self.top() + i * LINE;
            // Use an explicit caret glyph to preserve the neighbouring letters.
            let label = if i == self.active {
                let (left, right) = text.split_at(self.caret - start);
                format!("{left}|{right}")
            } else {
                text.to_owned()
            };
            view.label(
                &label,
                Area(x + 16, top, w - 32, LINE),
                FONT as u32,
                false,
                false,
            )?;
        }
        if self.lines[0] > 0 {
            view.canvas.fill(x + 6, y + 8, 3, 10, 0);
        }
        if self.lines.last().copied() != Some(self.text.len()) {
            view.canvas.fill(x + 6, y + h - 18, 3, 10, 0);
        }
        Ok(())
    }
}

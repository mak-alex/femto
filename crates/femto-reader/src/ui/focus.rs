//! Manual line guide. Keep the cached page unchanged and mark its margins.
//! No timer, reflow or disk traffic is needed between lines.
use super::{Action, Effect, Reader, ReaderUi, Result};

impl ReaderUi {
    /// A guide move on the already journaled page needs no new position write.
    pub fn focus_on_saved_page(&self, reader: &Reader) -> bool {
        self.focus_line.is_some()
            && self.panel.is_none()
            && reader
                .state
                .books
                .get(&reader.document.metadata.id)
                .is_some_and(|book| book.position == reader.position())
    }

    pub(super) fn focus_turn(
        &mut self,
        reader: &mut Reader,
        next: bool,
        index: usize,
    ) -> Result<Effect> {
        let count = reader.page().lines.len();
        let line = index.min(count.saturating_sub(1));
        if (next && line + 1 < count) || (!next && line > 0) {
            self.focus_line = Some(if next { line + 1 } else { line - 1 });
            return Ok(Effect::Redraw);
        }
        let result = self.navigate(reader, if next { Action::Next } else { Action::Previous })?;
        if self.panel.is_none() && (self.is_navigating() || result == Effect::Redraw) {
            // The preceding page can still be paginating. Resolve its last
            // line against that page on the next render.
            self.focus_line = Some(if next { 0 } else { usize::MAX });
        }
        Ok(result)
    }

    pub(super) fn guide(&self, reader: &Reader, pixels: &mut [u8]) {
        let Some(index) = self.focus_line else { return };
        let lines = &reader.page().lines;
        let Some(line) = lines.get(index.min(lines.len().saturating_sub(1))) else {
            return;
        };
        let layout = reader.state.layout;
        let width = layout.width as usize;
        let middle = (line.baseline - (line.ascent - line.descent) / 2.).round() as usize;
        let size = (layout.margin as usize).saturating_sub(2).clamp(3, 12);
        for (y, row) in pixels
            .chunks_exact_mut(width)
            .enumerate()
            .skip(middle.saturating_sub(size))
            .take(2 * size + 1)
        {
            let reach = size.saturating_sub(y.abs_diff(middle));
            row[..reach].fill(0);
            row[width - reach..].fill(0);
        }
    }
}

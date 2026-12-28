//! Link hit testing uses the actual shaper output, including RTL cluster order.
//! Opening a note leaves the pagination, prepared frames and history alone.

use super::Reader;
use crate::{
    Error, Result,
    document::{Block, Chapter, DocumentLink},
    layout::{LayoutConfig, Locator, Page},
    pagination::note_range,
};

const MAX_TEXT_BYTES: usize = 32 * 1024;

fn visible(page: &Page, link: &DocumentLink) -> bool {
    link.start < page.end && link.end > page.start
}

/// Index in the supplied chapter links. A precise hit on any link always
/// wins over the extra finger room around a small note reference.
pub(crate) fn note_hit(
    page: &Page,
    x: u32,
    y: u32,
    links: &[DocumentLink],
    config: LayoutConfig,
) -> Option<usize> {
    let index = hit(page, x, y, links, config, true)?;
    links[index].noteref.then_some(index)
}

fn hit(
    page: &Page,
    x: u32,
    y: u32,
    links: &[DocumentLink],
    config: LayoutConfig,
    notes: bool,
) -> Option<usize> {
    if x >= config.width
        || y >= config.height
        || !links
            .iter()
            .any(|link| (!notes || link.noteref) && visible(page, link))
    {
        return None;
    }
    let expand = notes && !(config.width - x <= 64 && y < 64);
    let (x, y) = (x as f32, y as f32);
    for image in &page.images {
        if x >= image.x as f32
            && x < image.x as f32 + image.size.width as f32
            && y >= image.y as f32
            && y < image.y as f32 + image.size.height as f32
            && let Some(index) = links.iter().position(|link| {
                visible(page, link) && link.start <= image.location && link.end > image.location
            })
        {
            return Some(index);
        }
    }
    let mut nearest = None;
    let mut distance = f32::INFINITY;
    for line in &page.lines {
        let top = line.baseline - line.ascent;
        let bottom = line.baseline + line.descent;
        let on_line = (top..bottom).contains(&y);
        let dy = (top - y).max(y - bottom).max(0.0);
        if !on_line && (!expand || dy > (line.height * 0.2).clamp(4., 9.)) {
            continue;
        }
        for glyph in &line.glyphs {
            if glyph.advance <= 0.0 {
                continue;
            }
            let right = glyph.x + glyph.advance;
            let exact = on_line && (glyph.x..right).contains(&x);
            let dx = (glyph.x - x).max(x - right).max(0.0);
            if !exact && (!expand || dx > (glyph.size * 0.6).clamp(12., 16.)) {
                continue;
            }
            let start = Locator {
                byte: glyph.cluster,
                ..line.start
            };
            let end = Locator {
                byte: line
                    .glyphs
                    .iter()
                    .map(|g| g.cluster)
                    .filter(|byte| *byte > glyph.cluster)
                    .min()
                    .unwrap_or(line.end.byte),
                ..line.start
            };
            let Some(index) = links
                .iter()
                .position(|link| visible(page, link) && link.start < end && link.end > start)
            else {
                continue;
            };
            if exact {
                return Some(index);
            }
            // Prefer a marker in the same line to one just above or below.
            let score = dx * dx + 4. * dy * dy + if on_line { 0. } else { 256. };
            if links[index].noteref && score < distance {
                nearest = Some(index);
                distance = score;
            }
        }
    }
    nearest
}

impl Reader {
    /// Returns the page-link index under a logical display coordinate.
    pub fn link_at(&self, x: u32, y: u32) -> Option<usize> {
        let page = self.page();
        let index = hit(page, x, y, &self.links, self.state.layout, false)?;
        Some(
            self.links[..index]
                .iter()
                .filter(|link| visible(page, link))
                .count(),
        )
    }

    /// Resolve a tapped note without turning a page or changing reading state.
    pub fn footnote_at(&mut self, x: u32, y: u32) -> Result<Option<(String, String)>> {
        let Some(index) = note_hit(self.page(), x, y, &self.links, self.state.layout) else {
            return Ok(None);
        };
        self.open_note(index)
    }

    /// Takes an index into page_links(), just like preview_link().
    pub fn footnote(&mut self, index: usize) -> Result<Option<(String, String)>> {
        let (index, _) = self
            .links
            .iter()
            .enumerate()
            .filter(|(_, link)| visible(self.page(), link))
            .nth(index)
            .ok_or_else(|| Error::Document("page link out of range".into()))?;
        self.open_note(index)
    }

    fn open_note(&mut self, index: usize) -> Result<Option<(String, String)>> {
        let link = &self.links[index];
        if !link.noteref {
            return Ok(None);
        }
        let base = self
            .document
            .document_href(self.page().start.chapter)
            .ok_or_else(|| Error::Document("document out of range".into()))?
            .clone();
        let (chapter, target) = self.document.resolve_note(&base, &link.href)?;
        let marker: String = link.label.trim().chars().take(64).collect();
        let body = note_text(&chapter, target, &marker);
        Ok((!body.is_empty()).then_some((marker, body)))
    }
}

fn note_text(chapter: &Chapter, target: Locator, marker: &str) -> String {
    // Without a declared body use only the target paragraph, never later notes.
    let range = note_range(chapter, target).unwrap_or_else(|| {
        target..Locator {
            byte: 0,
            block: target.block.saturating_add(1),
            ..target
        }
    });
    let mut body = String::new();
    for (i, block) in chapter
        .blocks
        .iter()
        .enumerate()
        .take(range.end.block.saturating_add(1))
        .skip(range.start.block)
    {
        let Block::Text(p) = block else { continue };
        let from = if i == range.start.block {
            range.start.byte
        } else {
            0
        };
        let to = if i == range.end.block {
            range.end.byte
        } else {
            p.text.len()
        };
        let Some(line) = p
            .text
            .get(from..to)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !body.is_empty() && body.len() < MAX_TEXT_BYTES {
            body.push('\n');
        }
        let remaining = MAX_TEXT_BYTES - body.len();
        if line.len() > remaining {
            for c in line.chars() {
                if c.len_utf8() > MAX_TEXT_BYTES - body.len() {
                    break;
                }
                body.push(c);
            }
            while body.len() > MAX_TEXT_BYTES - '…'.len_utf8() {
                body.pop();
            }
            body.push('…');
            break;
        }
        body.push_str(line);
    }
    if let Some((first, _)) = body.split_once('\n')
        && first.trim_matches(['[', ']']) == marker.trim_matches(['[', ']'])
    {
        body.drain(..=first.len());
    }
    body
}

pub(crate) fn draw_link_underlines(
    page: &Page,
    links: &[DocumentLink],
    config: LayoutConfig,
    pixels: &mut [u8],
) {
    let links: Vec<_> = links.iter().filter(|link| visible(page, link)).collect();
    if links.is_empty() {
        return;
    }
    for line in &page.lines {
        let mut clusters: Vec<_> = line.glyphs.iter().map(|glyph| glyph.cluster).collect();
        clusters.push(line.end.byte);
        clusters.sort_unstable();
        clusters.dedup();
        for glyph in &line.glyphs {
            if glyph.advance <= 0.0 {
                continue;
            }
            let start = Locator {
                byte: glyph.cluster,
                ..line.start
            };
            let next = clusters.partition_point(|byte| *byte <= glyph.cluster);
            let end = Locator {
                byte: clusters.get(next).copied().unwrap_or(line.end.byte),
                ..line.start
            };
            if !links
                .iter()
                .any(|link| link.start < end && link.end > start)
            {
                continue;
            }
            let left = glyph.x.floor().max(0.0) as u32;
            let right = (glyph.x + glyph.advance).ceil().max(0.0) as u32;
            let top = (glyph.y + glyph.size * 0.12).round().max(0.0) as u32;
            let thickness = (glyph.size / 18.0).round().max(1.0) as u32;
            for y in top..top.saturating_add(thickness).min(config.height) {
                let row = y as usize * config.width as usize;
                let start = row + left.min(config.width) as usize;
                let end = row + right.min(config.width) as usize;
                pixels[start..end].fill(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_last_paragraph_or_split_utf8_codepoint_cannot_overflow_the_panel() {
        for length in [MAX_TEXT_BYTES - 2, MAX_TEXT_BYTES, MAX_TEXT_BYTES + 4] {
            let mut chapter =
                Chapter::online(&format!("{}\nЁжик", "я".repeat(length / 2))).unwrap();
            let start = Locator::default();
            chapter.notes.push(start..Locator { block: 2, ..start });
            let body = note_text(&chapter, start, "[1]");
            assert!(body.ends_with('…'));
            assert!(body.len() <= MAX_TEXT_BYTES);
            assert!(body.chars().all(|c| c == 'я' || c == '…'));
        }
    }
}

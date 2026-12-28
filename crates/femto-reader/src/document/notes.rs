//! A note is a range in the original chapter, not a new reading position.
//! Load only its declared resource, without fetching any embedded images.
use super::{Block, Chapter, Document, Error, Locator, Result, Source};

fn note_id(id: &str) -> bool {
    let id = id.trim_start_matches('_');
    ["note", "footnote", "endnote", "fn", "ftn", "n_"]
        .iter()
        .any(|prefix| {
            id.get(..prefix.len())
                .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
                && id[prefix.len()..]
                    .trim_start_matches(['_', '-'])
                    .as_bytes()
                    .first()
                    .is_none_or(u8::is_ascii_digit)
        })
}

// Converters often leave just <a href="#fn1"><sup>1</sup></a>.
// Require both a note-like destination and a short marker. A table of
// contents or an ordinary reference to a chapter must keep its own action.
pub(super) fn legacy_reference(href: &str, label: &str) -> bool {
    let Some((path, id)) = href.split_once('#') else {
        return false;
    };
    let label = label.trim().trim_matches(['[', ']', '(', ')', '{', '}']);
    !label.is_empty()
        && label.len() <= 24
        && label
            .chars()
            .all(|c| c.is_numeric() || matches!(c, '*' | '†' | '‡'))
        && note_id(id)
        && !path.starts_with('/')
        && !path.contains([':', '?', '\\'])
}

fn heading(block: &Block) -> bool {
    matches!(block, Block::Text(p) if p.spans.first().is_some_and(|s| s.style.bold && s.style.scale > 1.0))
}

impl Chapter {
    pub(super) fn anchor(&self, name: &str) -> Result<Locator> {
        self.anchors
            .get(name)
            .copied()
            .ok_or_else(|| Error::Document(format!("missing anchor: {name}")))
    }

    fn infer_note(&mut self, at: Locator, opub: bool, supplemental: bool) {
        // A converted OPUB uses a small numbered heading followed by
        // paragraphs, and an anchor for *every* paragraph. In other books
        // the next explicit note anchor is a stronger boundary.
        let following = self.blocks[at.block + 1..]
            .iter()
            .position(heading)
            .map(|i| i + at.block + 1)
            .unwrap_or(self.blocks.len());
        let mut end = Locator {
            block: following,
            byte: 0,
            ..at
        };
        if !opub
            && let Some(next) = self
                .anchors
                .iter()
                .filter(|(id, position)| **position > at && (supplemental || note_id(id)))
                .map(|(_, position)| *position)
                .min()
        {
            end = end.min(next);
        }
        // Without structural markers keep only the target paragraph, never
        // the rest of a regular chapter or unrelated text on the next page.
        if !supplemental && !heading(&self.blocks[at.block]) {
            end = end.min(Locator {
                block: at.block + 1,
                byte: 0,
                ..at
            });
        }
        self.notes.push(at..end);
    }
}

impl Document {
    /// Resolve a reference and its display text in a single read. Explicit
    /// EPUB note ranges take precedence over inferred legacy boundaries.
    pub fn resolve_note(&mut self, base: &str, href: &str) -> Result<(Chapter, Locator)> {
        let (index, fragment) = self.link_address(base, href)?;
        let (mut chapter, ..) = self.read_chapter(index, false, false)?;
        let at = match fragment {
            Some(id) => chapter.anchor(&id)?,
            None => Locator {
                chapter: index,
                ..Default::default()
            },
        };
        if at.block >= chapter.blocks.len() {
            return Err(Error::Document("empty note target".into()));
        }
        if matches!(self.source, Source::Fb2(_)) || !chapter.notes.iter().any(|r| r.contains(&at)) {
            let supplemental = index >= self.metadata.chapters.len();
            if matches!(self.source, Source::Fb2(_)) {
                // One FB2 notes section may hold several anchored paragraphs.
                chapter.notes.clear();
            }
            chapter.infer_note(at, matches!(self.source, Source::Opub(_)), supplemental);
        }
        Ok((chapter, at))
    }
}

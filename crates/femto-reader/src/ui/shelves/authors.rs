//! The author tab and the Authors shelf share an index of display names.
//! Nothing is written to the book, the library cache or the detail view.
use super::{Library, library_key};
use crate::document::numbered_byline;
use std::path::Path;

fn primary(library: &Library, book: usize) -> &str {
    let meta = &library.entries[book].metadata;
    meta.tags.authors.first().unwrap_or(&meta.author).trim()
}

type Candidate<'a> = (&'a Path, &'a str, usize);

fn full_word(word: &str) -> bool {
    word.chars().count() > 1 && word.chars().all(char::is_alphabetic)
}

// A numbered OPUB with no creator falls back to "First Last" from its
// filename. Other volumes can carry "Last First [Middle]" internally.
// Require the short reversed form as evidence, rejecting the entire set
// on an incompatible byline, initial or second distinct middle name.
fn representative(library: &Library, set: &[Candidate<'_>]) -> Option<usize> {
    let byline = set[0].1;
    let (first, last) = byline.split_once(' ')?;
    if !full_word(first) || !full_word(last) || first == last {
        return None;
    }
    let mut short = None;
    let mut middle = None;
    for &(_, _, book) in set {
        let author = primary(library, book);
        if author == byline {
            continue;
        }
        let mut words = author.split_whitespace();
        if words.next()? != last || words.next()? != first {
            return None;
        }
        if let Some(name) = words.next() {
            if !full_word(name) || words.next().is_some() || middle.is_some_and(|n| n != name) {
                return None;
            }
            middle = Some(name);
        } else {
            short = Some(book);
        }
    }
    short
}

fn resolve_opub_names(library: &Library, labels: &mut [usize]) {
    let mut candidates = Vec::new();
    for (i, entry) in library.entries.iter().enumerate() {
        let tags = &entry.metadata.tags;
        if tags.authors.is_empty()
            && let [series] = tags.series.as_slice()
            && let Some((folder, byline)) = numbered_byline(&entry.path)
            && series.name == folder
            && let Some(parent) = entry.path.parent()
        {
            candidates.push((parent, byline, i));
        }
    }
    candidates.sort_unstable();
    for set in candidates.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
        if set.len() > 1
            && let Some(book) = representative(library, set)
        {
            for &(_, _, index) in set {
                labels[index] = book;
            }
        }
    }
}

// Only integer indices survive the first sort. A rank identifies both the
// stable alphabetical position and the heading to repeat after a page turn.
pub(super) struct Authors {
    ranks: Vec<usize>,
    headings: Vec<usize>,
}

impl Authors {
    pub(super) fn new(library: &Library) -> Self {
        let mut ranks: Vec<_> = (0..library.entries.len()).collect();
        resolve_opub_names(library, &mut ranks);
        let mut keys: Vec<_> = ranks
            .iter()
            .enumerate()
            .map(|(i, &book)| (library_key(primary(library, book)), i))
            .collect();
        keys.sort_unstable();
        let mut headings = Vec::new();
        for group in keys.chunk_by(|a, b| a.0 == b.0) {
            let rank = headings.len();
            headings.push(ranks[group[0].1]);
            for &(_, book) in group {
                ranks[book] = rank;
            }
        }
        Self { ranks, headings }
    }

    pub(super) fn heading<'a>(&self, library: &'a Library, book: usize) -> (usize, &'a str) {
        let rank = self.ranks[book];
        (rank, primary(library, self.headings[rank]))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BookList, Kind, Language};
    use super::*;
    use crate::{
        document::{BookTags, Series},
        state::{LibraryEntry, LibraryMetadata},
    };

    fn library(names: &[&str]) -> Library {
        let entries = names
            .iter()
            .enumerate()
            .map(|(i, &author)| LibraryEntry {
                path: format!("Мир/05.Цикл/{i:02}.Роберт Сальваторе-Книга-1999.opub").into(),
                metadata: LibraryMetadata {
                    id: i.to_string(),
                    title: format!("Книга {i}"),
                    language: "ru".into(),
                    author: author.into(),
                    tags: BookTags {
                        series: vec![Series {
                            name: "Цикл".into(),
                            number: Some(i.to_string()),
                        }],
                        ..Default::default()
                    },
                },
            })
            .collect();
        Library {
            entries,
            ..Default::default()
        }
    }

    const DIRECT: &str = "Роберт Сальваторе";
    const SHORT: &str = "Сальваторе Роберт";
    const FULL: &str = "Сальваторе Роберт Энтони";

    #[test]
    fn one_heading_and_one_shelf_keep_the_six_original_bylines() {
        let names = [SHORT, FULL, SHORT, SHORT, DIRECT, FULL];
        let lib = library(&names);
        let list = BookList::default();
        let shelves = list.groups(&lib, Kind::Authors, Language::Russian);
        assert_eq!(shelves.len(), 1);
        assert_eq!(shelves[0].label, SHORT);
        assert_eq!(shelves[0].members.len(), names.len());
        for (i, name) in names.iter().enumerate() {
            assert_eq!(list.author_heading(&lib, i), (0, SHORT));
            assert_eq!(&lib.entries[i].metadata.author, name);
        }
    }

    #[test]
    fn conflicting_names_and_initials_make_the_match_ambiguous() {
        for conflict in [
            "Сальваторе Роберт Антон",
            "Сальваторе Роберт А.",
            "Другой автор",
        ] {
            let lib = library(&[SHORT, DIRECT, FULL, conflict]);
            let index = Authors::new(&lib);
            for (i, entry) in lib.entries.iter().enumerate() {
                assert_eq!(index.heading(&lib, i).1, entry.metadata.author);
            }
        }
        let lib = library(&[DIRECT, FULL]);
        let index = Authors::new(&lib);
        assert_ne!(index.heading(&lib, 0).0, index.heading(&lib, 1).0);
    }

    #[test]
    fn require_the_same_numbered_opub_folder_and_filename_byline() {
        for path in [
            "Другой мир/05.Цикл/02.Роберт Сальваторе-Книга-1999.opub",
            "Мир/06.Другая серия/02.Роберт Сальваторе-Книга-1999.opub",
            "Мир/05.Цикл/02.Роберт Сальваторе-Книга-1999.fb2",
            "Мир/05.Цикл/02.Роберт Сальваторе-Книга.opub",
            "Мир/05.Цикл/02.Другой Автор-Книга-1999.opub",
        ] {
            let mut lib = library(&[DIRECT, SHORT]);
            lib.entries[1].path = path.into();
            let index = Authors::new(&lib);
            assert_ne!(index.heading(&lib, 0).0, index.heading(&lib, 1).0, "{path}");
        }
    }

    #[test]
    fn a_coauthor_credit_is_never_evidence_of_a_reversed_byline() {
        let mut lib = library(&[DIRECT, SHORT]);
        let meta = &mut lib.entries[1].metadata;
        meta.tags.authors = vec![SHORT.into(), "Соавтор".into()];
        meta.author = meta.tags.authors.join(", ");
        let list = BookList::default();
        assert_eq!(list.author_heading(&lib, 0).1, DIRECT);
        assert_eq!(list.author_heading(&lib, 1).1, SHORT);
        assert_eq!(list.groups(&lib, Kind::Authors, Language::Russian).len(), 3);
    }
}

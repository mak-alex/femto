//! Recover series discarded during conversion or omitted in a source FB2.
//! Use only the completed catalog, without reopening any book.
use super::{LibraryEntry, library_key};
use crate::document::{BookTags, numbered_fb2, roman, split_title_volume};
use std::{collections::BTreeMap, path::PathBuf};

fn omnibus(title: &str) -> Option<(&str, &str)> {
    // Most titles end in an ordinary word. Skip those without allocating.
    let end = title.trim_end().trim_end_matches('.').as_bytes().last()?;
    if !end.is_ascii_digit() && !b"IVXLC".contains(&end.to_ascii_uppercase()) {
        return None;
    }
    let (rest, number) = split_title_volume(title)?;
    let (name, kind) = rest
        .trim_end_matches('.')
        .rsplit_once(char::is_whitespace)?;
    if !matches!(kind.to_lowercase().as_str(), "омнибус" | "omnibus") {
        return None;
    }
    let name = name.trim_end_matches(|c: char| c.is_whitespace() || ".:-–—".contains(c));
    let numeric = (1..=3).contains(&number.len()) && number.bytes().all(|d| d.is_ascii_digit());
    (BookTags::label_valid(name)
        && name.chars().any(char::is_alphabetic)
        && (numeric || roman(number).is_some()))
    .then_some((name, number))
}

fn compatible(key: &str, series: &str) -> bool {
    let name = library_key(series);
    name == key
        || name
            .split_once(':')
            .is_some_and(|(_, tail)| tail.trim() == key)
}

// A local series can have a different name in another numbered directory.
// An omnibus instead carries its identifying name directly in the title.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Source {
    Folder(PathBuf),
    Omnibus(String),
}

fn hint(entry: &LibraryEntry) -> Option<(Source, &str, &str)> {
    if let Some((base, number)) = omnibus(&entry.metadata.title) {
        return Some((Source::Omnibus(library_key(base)), base, number));
    }
    let (name, number) = numbered_fb2(&entry.path)?;
    Some((
        Source::Folder(entry.path.parent()?.to_owned()),
        name,
        number,
    ))
}

pub(super) fn apply(entries: &mut [LibraryEntry]) {
    // A sequence may carry a world prefix absent from the folder or title.
    // Propagate a unique spelling, never guess between two worlds.
    let mut names = BTreeMap::<Source, Option<String>>::new();
    for entry in entries.iter() {
        if entry.metadata.tags.series.is_empty() {
            continue;
        }
        let Some((source, base, _)) = hint(entry) else {
            continue;
        };
        let key = library_key(base);
        for series in &entry.metadata.tags.series {
            if compatible(&key, &series.name) {
                let stored = names
                    .entry(source)
                    .or_insert_with(|| Some(series.name.clone()));
                if let Some(name) = stored
                    && library_key(name) != library_key(&series.name)
                {
                    *stored = None;
                }
                break;
            }
        }
    }
    for entry in entries {
        let Some((source, base, number)) = hint(entry) else {
            continue;
        };
        let key = library_key(base);
        let series = &entry.metadata.tags.series;
        let name = if let Some(tag) = series.iter().find(|tag| compatible(&key, &tag.name)) {
            if tag.number.is_some() {
                continue;
            }
            tag.name.clone()
        } else if series.is_empty() || matches!(source, Source::Folder(_)) {
            // Preserve a book's other cycles. The selected local series gets
            // its own position, never a volume copied from another cycle.
            names
                .get(&source)
                .and_then(Option::as_deref)
                .unwrap_or(base)
                .to_owned()
        } else {
            continue;
        };
        let number = number.to_owned();
        entry.metadata.tags.add_series(name, Some(&number));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_numbered_omnibus_titles_are_eligible() {
        assert_eq!(omnibus("Мир. Омнибус. Том 03"), Some(("Мир", "03")));
        assert_eq!(
            omnibus("One: Two — Omnibus. Vol. IV."),
            Some(("One: Two", "IV"))
        );
        for title in [
            "Том 4",
            "Омнибус. Том 4",
            "Мир: Омнибус",
            "Мир: Омнибус. 2024",
            "Мир: Омнибус. Том 2024",
            "Мир: Омнибус. Том IIII",
            "Мир: Том I",
            "Мир: Омнибус. Том IV. Эпилог",
            "Мир: Омнибус. Том MIX",
        ] {
            assert_eq!(omnibus(title), None, "{title}");
        }
    }
}

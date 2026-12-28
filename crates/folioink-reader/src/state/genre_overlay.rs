//! Read-only imports and explicit user choices are applied to snapshots only.
//! Both are keyed by the book's existing SHA-256, independent of path or title.
use super::{Library, LibraryEntry, atomic_write};
use crate::{
    document::BookTags,
    library_cache::{Cache, safe_path},
};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::Path,
};

const IMPORT: &str = "picco-genres.tsv";
const CUSTOM: &str = "custom-genres.tsv";
const MAGIC: &str = "# FolioInk custom genres v1\n";
const LIMIT: usize = 512 * 1024;
const INVALID: &str = "Некорректный файл жанров";
const TOO_BIG: &str = "Превышен лимит жанров";

fn read(root: &Path, name: &str) -> Result<String, String> {
    let path = root.join(name);
    #[cfg(target_os = "espidf")]
    let meta = fs::metadata(&path);
    #[cfg(not(target_os = "espidf"))]
    let meta = fs::symlink_metadata(&path);
    let meta = match meta {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(String::new()),
        other => other.map_err(|e| e.to_string())?,
    };
    if !meta.is_file() || meta.len() > LIMIT as u64 {
        return Err(INVALID.into());
    }
    let mut data = String::with_capacity(meta.len() as usize + 1);
    fs::File::open(path)
        .and_then(|f| f.take(LIMIT as u64 + 1).read_to_string(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() > LIMIT || (name == CUSTOM && !data.starts_with(MAGIC)) {
        return Err(INVALID.into());
    }
    Ok(data)
}

fn valid_label(label: &str) -> bool {
    BookTags::label_valid(label) && !label.contains([',', ':'])
}

fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

// Validate the whole layer before mutating any entries. Borrow labels from a
// single buffer, without allocating a map or one String per unmatched tag.
fn parse(data: &str, custom: bool) -> Result<Vec<(&str, &str)>, String> {
    let mut rows = Vec::new();
    for line in data.lines().skip(usize::from(custom)) {
        let (id, labels) = line.split_once('\t').ok_or(INVALID)?;
        if !valid_id(id) || (!(custom && labels.is_empty()) && !labels.split(',').all(valid_label))
        {
            return Err(INVALID.into());
        }
        if rows.len() == 4096 || labels.split(',').count() > BookTags::GENRES {
            return Err(TOO_BIG.into());
        }
        rows.push((id, labels));
    }
    rows.sort_unstable_by_key(|row| row.0);
    if rows.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(INVALID.into());
    }
    Ok(rows)
}

fn is_opub(entry: &LibraryEntry) -> bool {
    entry
        .path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("opub"))
}

fn check_budget<'a>(matches: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut remaining = LIMIT;
    for labels in matches {
        let overhead = labels.split(',').count() * std::mem::size_of::<String>();
        remaining = remaining
            .checked_sub(labels.len() + overhead)
            .ok_or(TOO_BIG)?;
    }
    Ok(())
}

fn layer(root: &Path, name: &str, entries: &mut [LibraryEntry]) -> Result<(), String> {
    let custom = name == CUSTOM;
    if entries.is_empty() || (!custom && !entries.iter().any(is_opub)) {
        return Ok(());
    }
    let data = read(root, name)?;
    if data.is_empty() {
        return Ok(());
    }
    let rows = parse(&data, custom)?;
    let lookup = |entry: &LibraryEntry| {
        if !custom && !is_opub(entry) {
            return None;
        }
        let i = rows
            .binary_search_by_key(&entry.metadata.id.as_str(), |row| row.0)
            .ok()?;
        Some(rows[i].1)
    };
    // Account for duplicate files that share one hash.
    check_budget(entries.iter().filter_map(lookup))?;
    for entry in entries {
        if let Some(labels) = lookup(entry) {
            let tags = &mut entry.metadata.tags;
            if custom {
                tags.genres.clear();
            }
            for genre in labels.split(',') {
                tags.add_genre(genre);
            }
        }
    }
    Ok(())
}

pub(super) fn apply(root: &Path, library: &mut Library) {
    for name in [IMPORT, CUSTOM] {
        if let Err(error) = layer(root, name, &mut library.entries) {
            library.record_error(format!("{name}: {error}"));
        }
    }
}

impl Library {
    /// Some replaces all visible genres, including an explicit empty list.
    /// None removes the override and restores native and imported metadata.
    pub fn set_custom_genres(
        &mut self,
        root: &Path,
        index: usize,
        genres: Option<Vec<String>>,
    ) -> Result<(), String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let entry = self.entries.get(index).ok_or(INVALID)?;
        let id = &entry.metadata.id;
        if !valid_id(id) || !safe_path(&root, &entry.path) {
            return Err(INVALID.into());
        }
        let restored = if genres.is_none() {
            let mut original = entry.clone();
            let (cache, _) = Cache::open(&root, 4096);
            original.metadata = cache
                .get(&entry.path, id, true)
                .ok_or("Обновите библиотеку")?
                .0;
            drop(cache);
            layer(&root, IMPORT, std::slice::from_mut(&mut original))?;
            original.metadata.tags.genres
        } else {
            Vec::new()
        };
        let data = read(&root, CUSTOM)?;
        let mut rows = parse(&data, true)?;
        rows.retain(|row| row.0 != id);
        let labels;
        if let Some(values) = &genres {
            if values.len() > BookTags::GENRES
                || values
                    .iter()
                    .enumerate()
                    .any(|(i, s)| !valid_label(s) || values[..i].contains(s))
            {
                return Err(INVALID.into());
            }
            let mut tags = entry.metadata.tags.clone();
            tags.genres.clone_from(values);
            if !tags.valid() {
                return Err(INVALID.into());
            }
            labels = values.join(",");
            rows.push((id, &labels));
        }
        if rows.len() > 4096 {
            return Err(TOO_BIG.into());
        }
        rows.sort_unstable_by_key(|row| row.0);
        check_budget(self.entries.iter().filter_map(|other| {
            let i = rows
                .binary_search_by_key(&other.metadata.id.as_str(), |row| row.0)
                .ok()?;
            Some(rows[i].1)
        }))?;
        let size = MAGIC.len()
            + rows
                .iter()
                .map(|(key, values)| key.len() + values.len() + 2)
                .sum::<usize>();
        if size > LIMIT {
            return Err(TOO_BIG.into());
        }
        let mut out = String::with_capacity(size);
        out.push_str(MAGIC);
        for (key, values) in rows {
            out.push_str(key);
            out.push('\t');
            out.push_str(values);
            out.push('\n');
        }
        drop(data);
        atomic_write(&root.join(CUSTOM), out.as_bytes()).map_err(|e| e.to_string())?;
        let visible = genres.unwrap_or(restored);
        let id = id.clone();
        for other in &mut self.entries {
            if other.metadata.id == id {
                other.metadata.tags.genres.clone_from(&visible);
            }
        }
        Ok(())
    }
}

//! Build one category at a time. Store book indices, never copies of books.
//! Only the visible menu page needs title strings on each button press.
use super::{Command, Effect, Language, Library, Panel, Reader, ReaderUi, Result};
use crate::{
    document::{Series, roman, split_title_volume},
    state::{LibraryMetadata, library_key},
};
use std::{borrow::Cow, cell::OnceCell, collections::BTreeMap};

mod authors;
use authors::Authors;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Tab {
    Recent,
    #[default]
    Title,
    Author,
    Volume,
}

impl Tab {
    pub(super) fn label(self, language: Language) -> &'static str {
        match (self, language) {
            (Self::Recent, Language::Russian) => "Недавние",
            (Self::Recent, Language::Kazakh) => "Соңғылар",
            (Self::Title, Language::Russian) => "Название",
            (Self::Title, Language::Kazakh) => "Атауы",
            (Self::Author, Language::Russian) => "Автор",
            (Self::Author, Language::Kazakh) => "Автор",
            (Self::Volume, Language::Russian) => "Том",
            (Self::Volume, Language::Kazakh) => "Том",
            (Self::Recent, Language::English) => "Recent",
            (Self::Title, Language::English) => "Title",
            (Self::Author, Language::English) => "Author",
            (Self::Volume, Language::English) => "Volume",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Header {
    Search,
    Sort(Tab),
    Filter(Kind),
}

#[derive(Default)]
pub(super) struct BookList {
    pub(super) details: Option<super::library_view::BookDetails>,
    pub(super) genre_editor: Option<super::library_view::GenreEditor>,
    pub(super) tab: Tab,
    pub(super) reversed: bool,
    // Return to the last ordinary tab and direction when the series is cleared.
    before_volume: (Tab, bool),
    pub(super) focus: Option<Header>,
    pub(super) search_from_list: bool,
    pub(super) show_refresh: bool,
    series: Option<Group>,
    genre: Option<Group>,
    // Keep full memberships when narrowing choices. Clearing the other
    // filter must immediately bring its excluded books back into scope.
    choices: Vec<(Group, usize)>,
    order: Vec<usize>,
    authors: OnceCell<Authors>,
}

impl BookList {
    pub(super) fn tabs(&self) -> &'static [Tab] {
        const ALL: [Tab; 4] = [Tab::Recent, Tab::Title, Tab::Author, Tab::Volume];
        if self.series.is_some() {
            &ALL
        } else {
            &ALL[..3]
        }
    }

    fn select_tab(&mut self, tab: Tab, reversed: bool) {
        if self.tab != Tab::Volume && tab == Tab::Volume {
            self.before_volume = (self.tab, self.reversed);
        }
        self.tab = tab;
        self.reversed = reversed;
    }

    fn set_series(&mut self, series: Option<Group>) {
        self.series = series;
        if self.series.is_some() {
            self.select_tab(Tab::Volume, false);
        } else if self.tab == Tab::Volume {
            (self.tab, self.reversed) = self.before_volume;
        }
    }

    pub(super) fn selected_series<'a>(
        &self,
        library: &'a Library,
        book: usize,
    ) -> Option<&'a Series> {
        self.series.as_ref()?.member(book)?.series(library)
    }

    pub(super) fn author_heading<'a>(&self, library: &'a Library, book: usize) -> (usize, &'a str) {
        self.authors
            .get_or_init(|| Authors::new(library))
            .heading(library, book)
    }

    fn filter(&self, kind: Kind) -> Option<&Group> {
        match kind {
            Kind::Series => self.series.as_ref(),
            Kind::Genres => self.genre.as_ref(),
            Kind::Authors => None,
        }
    }

    pub(super) fn filter_label(&self, kind: Kind) -> Option<&str> {
        self.filter(kind).map(|g| g.label.as_str())
    }

    pub(super) fn dismiss_filter(&mut self) {
        self.choices = Vec::new();
    }

    fn prepare_choices(&mut self, library: &Library, kind: Kind, language: Language) {
        let (other, all) = match kind {
            Kind::Series => (
                &self.genre,
                match language {
                    Language::English => "All series",
                    Language::Russian => "Все серии",
                    Language::Kazakh => "Барлық серия",
                },
            ),
            Kind::Genres => (
                &self.series,
                match language {
                    Language::English => "All genres",
                    Language::Russian => "Все жанры",
                    Language::Kazakh => "Барлық жанр",
                },
            ),
            Kind::Authors => unreachable!("authors use a sort tab"),
        };
        let count = other
            .as_ref()
            .map_or(library.entries.len(), |g| g.members.len());
        self.choices = vec![(
            Group {
                label: all.into(),
                members: Vec::new(),
            },
            count,
        )];
        for group in self.collect_groups(library, kind, language) {
            let count = other.as_ref().map_or(group.members.len(), |o| {
                group.members.iter().filter(|m| o.contains(m.book)).count()
            });
            if count > 0 {
                self.choices.push((group, count));
            }
        }
    }

    pub(super) fn restore_filters(
        &mut self,
        library: &Library,
        language: Language,
        previous: Self,
    ) {
        let series = previous.filter_label(Kind::Series);
        let genre = previous.filter_label(Kind::Genres);
        let find = |kind, label: &str| {
            let key = library_key(label);
            self.collect_groups(library, kind, language)
                .into_iter()
                .find(|g| library_key(&g.label) == key)
        };
        (self.series, self.genre) = (
            series.and_then(|name| find(Kind::Series, name)),
            genre.and_then(|name| find(Kind::Genres, name)),
        );
        self.before_volume = previous.before_volume;
        if self.series.is_none() && previous.tab == Tab::Volume {
            (self.tab, self.reversed) = self.before_volume;
        } else {
            (self.tab, self.reversed) = (previous.tab, previous.reversed);
        }
    }

    fn has_order(&self, library: &Library) -> bool {
        self.series.is_some() || self.genre.is_some() || self.order.len() == library.entries.len()
    }

    // Every library scan has already sorted by normalized title. Use that
    // order to resolve ties and only retain indices after a change of sort.
    fn sort(&mut self, library: &Library, reader: &Reader) {
        let entries = &library.entries;
        self.order.clear();
        match (self.series.as_ref(), self.genre.as_ref()) {
            (None, None) => self.order.extend(0..entries.len()),
            (Some(g), None) | (None, Some(g)) => {
                self.order.extend(g.members.iter().map(|m| m.book))
            }
            (Some(series), Some(genre)) => self.order.extend(
                series
                    .members
                    .iter()
                    .map(|m| m.book)
                    .filter(|&i| genre.contains(i)),
            ),
        }
        let reversed = self.reversed;
        match self.tab {
            Tab::Title => {
                if reversed {
                    self.order.reverse();
                }
            }
            Tab::Recent => self.order.sort_by_cached_key(|&i| {
                let last = reader.state.books.get(&entries[i].metadata.id);
                let stamp = last.map_or(0, |b| b.last_opened);
                (last.is_none(), if reversed { stamp } else { !stamp })
            }),
            Tab::Author => {
                let authors = self.authors.get_or_init(|| Authors::new(library));
                self.order.sort_unstable_by_key(|&i| {
                    let (rank, author) = authors.heading(library, i);
                    (author.is_empty(), if reversed { !rank } else { rank }, i)
                });
            }
            Tab::Volume => {
                let series = self.series.as_ref().expect("volume tab requires a series");
                // The input is in title order. Keep every format, but move
                // the open copy to the front of identical titles. Stable
                // volume sorting still takes precedence over this tie-break.
                if let Some(i) = self
                    .order
                    .iter()
                    .position(|&book| entries[book].metadata.id == reader.document.metadata.id)
                {
                    let title = &entries[self.order[i]].metadata.title;
                    let n = self.order[..i]
                        .iter()
                        .rev()
                        .take_while(|&&book| entries[book].metadata.title == *title)
                        .count();
                    self.order[i - n..=i].rotate_right(1);
                }
                sort_volumes(&mut self.order, library, reversed, |&i| {
                    series.member(i).unwrap()
                });
            }
        }
    }

    pub(super) fn step_header(&mut self, next: bool, filters: bool) -> Option<Effect> {
        use Header::{Filter, Search, Sort};
        let mut visible = std::iter::once(Search)
            .chain(self.tabs().iter().copied().map(Sort))
            .chain(
                [Filter(Kind::Series), Filter(Kind::Genres)]
                    .into_iter()
                    .filter(|_| filters),
            );
        let index = visible
            .clone()
            .take_while(|&h| self.focus != Some(h))
            .count();
        if next && self.focus.is_none() {
            return None;
        }
        if !next && index == 0 {
            return Some(Effect::Unchanged);
        }
        self.focus = visible.nth(if next { index + 1 } else { index - 1 });
        Some(Effect::Redraw)
    }
}

impl ReaderUi {
    pub(super) fn filter_selected(&self, kind: Kind, index: usize) -> bool {
        match self.book_list.filter_label(kind) {
            None => index == 0,
            Some(label) => {
                index != 0
                    && self
                        .book_list
                        .choices
                        .get(index)
                        .is_some_and(|(g, _)| g.label == label)
            }
        }
    }

    pub(super) fn filter_position(&self, kind: Kind) -> usize {
        (0..self.book_list.choices.len())
            .find(|&i| self.filter_selected(kind, i))
            .unwrap_or(0)
    }

    pub(super) fn apply_filter(&mut self, reader: &Reader, kind: Kind, index: usize) -> Effect {
        if self.panel == Some(Panel::Filter(kind)) && self.filter_selected(kind, index) {
            self.leave();
            return Effect::Redraw;
        }
        let selected = (index != 0).then(|| self.book_list.choices.swap_remove(index).0);
        match kind {
            Kind::Series => self.book_list.set_series(selected),
            Kind::Genres => self.book_list.genre = selected,
            Kind::Authors => unreachable!("authors use a sort tab"),
        }
        if self.panel == Some(Panel::Filter(kind)) {
            self.leave();
        }
        self.error = None;
        self.book_list.sort(&self.library, reader);
        self.selected = 0;
        Effect::Redraw
    }

    pub(super) fn enter_book_list(&mut self, reader: &Reader) {
        // A previous Authors/Series/Genres shelf can hold thousands of
        // indices. It is never the parent of this panel.
        self.groups = Vec::new();
        self.book_list.focus = None;
        // Keep the header stable when returning from a cancelled opening.
        self.book_list.show_refresh = self.scan_root.is_some();
        if self.book_list.tab == Tab::Recent || self.book_list.order.is_empty() {
            self.book_list.sort(&self.library, reader);
        }
    }

    pub(super) fn book_header(&mut self, reader: &mut Reader, header: Header) -> Result<Effect> {
        self.book_list.focus = None;
        self.error = None;
        match header {
            Header::Search => self.activate(reader, Command::Open(Panel::Search)),
            Header::Filter(kind) => self.activate(reader, Command::Open(Panel::Filter(kind))),
            Header::Sort(tab) => {
                let list = &mut self.book_list;
                list.select_tab(tab, list.tab == tab && !list.reversed);
                list.sort(&self.library, reader);
                self.selected = 0;
                Ok(Effect::Redraw)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Authors,
    Series,
    Genres,
}

impl Kind {
    pub(super) fn filter_title(self, language: Language) -> &'static str {
        match (self, language) {
            (Self::Series, Language::Russian) => "Серия",
            (Self::Series, Language::Kazakh) => "Серия",
            (Self::Genres, Language::Russian) => "Жанр",
            (Self::Genres, Language::Kazakh) => "Жанр",
            (Self::Genres, Language::English) => "Genre",
            _ => self.title(language),
        }
    }

    pub(super) fn title(self, language: Language) -> &'static str {
        let labels = language.labels();
        match self {
            Self::Authors => labels.authors,
            Self::Series => labels.series,
            Self::Genres => labels.genres,
        }
    }
}

pub(super) struct Group {
    pub(super) label: String,
    members: Vec<Member>,
}

impl Group {
    // Picker memberships keep the library's original order, even for series.
    fn member(&self, book: usize) -> Option<Member> {
        let i = self.members.binary_search_by_key(&book, |m| m.book).ok()?;
        Some(self.members[i])
    }

    fn contains(&self, book: usize) -> bool {
        self.member(book).is_some()
    }

    pub(super) fn series_for_row<'a>(
        &self,
        library: &'a Library,
        row: usize,
    ) -> Option<&'a Series> {
        self.members.get(row)?.series(library)
    }
}

#[derive(Clone, Copy)]
struct Member {
    book: usize,
    // Index in this book's list of series, not its volume number.
    series: Option<usize>,
}

impl Member {
    fn metadata(self, library: &Library) -> &LibraryMetadata {
        &library.entries[self.book].metadata
    }

    fn series(self, library: &Library) -> Option<&Series> {
        self.metadata(library).tags.series.get(self.series?)
    }

    fn volume(self, library: &Library) -> Option<&str> {
        self.series(library)?
            .number
            .as_deref()
            .filter(|s| !s.trim().is_empty())
    }
}

// A sequence may have no number, yet the title ends in "Том IV" or
// "Volume 3". Do not treat an arbitrary year or trailing digit as a volume.
pub(super) fn title_volume(title: &str) -> Option<&str> {
    let (_, number) = split_title_volume(title)?;
    numeric_volume(number).map(|_| number)
}

fn author_key(m: &LibraryMetadata) -> Option<String> {
    if !m.tags.authors.is_empty() {
        return None;
    }
    let mut words = m.author.split_whitespace();
    let first = words.next()?;
    let last = words.next_back()?;
    Some(library_key(&format!("{first} {last}")))
}

// Some collections alternate "World: Cycle" and "Cycle" in one series.
// Merge only if the suffix is unique and *all* entries agree on author.
fn join_series(map: &mut BTreeMap<String, Group>, library: &Library) {
    let mut aliases = BTreeMap::<String, Option<String>>::new();
    for key in map.keys() {
        if let Some((_, short)) = key.rsplit_once(':')
            && map.contains_key(short.trim())
        {
            aliases
                .entry(short.trim().to_owned())
                .and_modify(|v| *v = None)
                .or_insert_with(|| Some(key.clone()));
        }
    }
    for (short, long) in aliases {
        let Some(long) = long else { continue };
        let (Some(a), Some(b)) = (map.get(&short), map.get(&long)) else {
            continue;
        };
        let Some(author) = author_key(a.members[0].metadata(library)) else {
            continue;
        };
        if a.members
            .iter()
            .chain(&b.members)
            .any(|m| author_key(m.metadata(library)).as_ref() != Some(&author))
        {
            continue;
        }
        let source = map.remove(&short).unwrap();
        let dest = &mut map.get_mut(&long).unwrap().members;
        dest.extend(source.members);
        dest.sort_by_key(|m| m.book);
        dest.dedup_by_key(|m| m.book);
    }
}

fn numeric_volume(n: &str) -> Option<u64> {
    let value = if n.contains(',') {
        n.replace(',', ".").parse::<f64>().ok()?
    } else if let Ok(n) = n.parse::<f64>() {
        n
    } else {
        f64::from(roman(n)?)
    };
    (value.is_finite() && value >= 0.0).then(|| value.abs().to_bits())
}

// Use identical numbering on the Series shelf and in filtered book lists.
// Keep unnumbered books after the numbered ones in both directions.
fn sort_volumes<T>(
    items: &mut [T],
    library: &Library,
    reversed: bool,
    member: impl Fn(&T) -> Member,
) {
    let key = |item: &T| {
        let m = member(item);
        let (kind, number, label) = match m.volume(library).map(str::trim) {
            Some(n) => match numeric_volume(n) {
                Some(number) => (0, number, String::new()),
                None => (1, 0, library_key(n)),
            },
            None => match split_title_volume(&m.metadata(library).title)
                .and_then(|(_, n)| numeric_volume(n))
            {
                Some(number) => (0, number, String::new()),
                None => (2, 0, String::new()),
            },
        };
        (kind, (number, label))
    };
    if reversed {
        items.sort_by_cached_key(|item| {
            let (kind, value) = key(item);
            (kind, std::cmp::Reverse(value))
        });
    } else {
        items.sort_by_cached_key(key);
    }
}

pub(super) fn missing_genre(language: Language) -> &'static str {
    match language {
        Language::Russian => "Без жанра",
        Language::Kazakh => "Жанры жоқ",
        Language::English => "No genre",
    }
}

pub(super) fn is_genre(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.eq_ignore_ascii_case("unrecognised")
        && !tag.eq_ignore_ascii_case(missing_genre(Language::English))
        && !(tag.len() == missing_genre(Language::Kazakh).len()
            && tag
                .chars()
                .flat_map(char::to_lowercase)
                .eq("жанры жоқ".chars()))
        && !(tag.len() == missing_genre(Language::Russian).len()
            && tag
                .chars()
                .flat_map(char::to_lowercase)
                .eq("без жанра".chars()))
}

pub(super) fn genres(meta: &LibraryMetadata, language: Language) -> impl Iterator<Item = &str> {
    meta.tags
        .genres
        .iter()
        .map(|tag| tag.trim())
        .filter(|tag| is_genre(tag))
        .map(move |tag| language.genre(tag))
}

impl BookList {
    fn collect_groups(&self, library: &Library, kind: Kind, language: Language) -> Vec<Group> {
        let mut map = BTreeMap::new();
        let mut untagged = Vec::new();
        for (book, entry) in library.entries.iter().enumerate() {
            let meta = &entry.metadata;
            let mut add = |label: &str, series| {
                if label.trim().is_empty() {
                    return;
                }
                let group = map
                    .entry(library_key(label.trim()))
                    .or_insert_with(|| Group {
                        label: label.trim().to_owned(),
                        members: Vec::new(),
                    });
                if group.members.last().is_none_or(|m| m.book != book) {
                    group.members.push(Member { book, series });
                }
            };
            match kind {
                Kind::Authors if meta.tags.authors.is_empty() => {
                    add(self.author_heading(library, book).1, None)
                }
                Kind::Authors => {
                    for a in &meta.tags.authors {
                        add(a, None)
                    }
                }
                Kind::Series => {
                    for (i, s) in meta.tags.series.iter().enumerate() {
                        add(&s.name, Some(i))
                    }
                }
                Kind::Genres => {
                    let mut tags = genres(meta, language).peekable();
                    if tags.peek().is_none() {
                        untagged.push(Member { book, series: None });
                    }
                    for tag in tags {
                        add(tag, None)
                    }
                }
            }
        }
        if kind == Kind::Series {
            join_series(&mut map, library);
        }
        let mut groups: Vec<_> = map.into_values().collect();
        if !untagged.is_empty() {
            groups.push(Group {
                label: missing_genre(language).into(),
                members: untagged,
            });
        }
        groups
    }

    fn groups(&self, library: &Library, kind: Kind, language: Language) -> Vec<Group> {
        let mut groups = self.collect_groups(library, kind, language);
        if kind == Kind::Series {
            for g in &mut groups {
                sort_volumes(&mut g.members, library, false, |&m| m);
            }
        }
        groups
    }
}

type Row = (String, Command);
pub(super) enum Menu<'a> {
    Fixed(Vec<Row>),
    Catalog(&'a [String]),
    Groups(Kind, &'a [Group]),
    Filter(&'a [(Group, usize)]),
    Members(&'a Library, Option<&'a Group>),
    Books(&'a Library),
    Delete(&'a Library, &'a [usize]),
    Selection(&'a Library, Cow<'a, [usize]>),
}

impl Menu<'_> {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Fixed(rows) => rows.len(),
            Self::Catalog(rows) => rows.len(),
            Self::Groups(_, groups) => groups.len(),
            Self::Filter(choices) => choices.len(),
            Self::Members(_, group) => group.map_or(0, |g| g.members.len()),
            Self::Books(lib) => lib.entries.len(),
            Self::Delete(_, indices) => indices.len(),
            Self::Selection(_, indices) => indices.len(),
        }
    }
    pub(super) fn get(&self, i: usize) -> Option<Row> {
        let (library, member, delete) = match self {
            Self::Fixed(rows) => return rows.get(i).cloned(),
            Self::Catalog(rows) => {
                return Some((
                    rows.get(i)?.clone(),
                    Command::Catalog(super::CatalogEvent::Activate(i)),
                ));
            }
            Self::Filter(choices) => {
                let (g, count) = choices.get(i)?;
                return Some((format!("{} ({count})", g.label), Command::ApplyFilter(i)));
            }
            Self::Groups(kind, groups) => {
                let g = groups.get(i)?;
                return Some((
                    format!("{} ({})", g.label, g.members.len()),
                    Command::Open(Panel::Members(*kind, i)),
                ));
            }
            Self::Members(lib, group) => (lib, *group.as_ref()?.members.get(i)?, false),
            Self::Books(lib) => (
                lib,
                Member {
                    book: i,
                    series: None,
                },
                false,
            ),
            Self::Delete(lib, indices) => (
                lib,
                Member {
                    book: *indices.get(i)?,
                    series: None,
                },
                true,
            ),
            Self::Selection(lib, indices) => (
                lib,
                Member {
                    book: *indices.get(i)?,
                    series: None,
                },
                false,
            ),
        };
        let m = &library.entries.get(member.book)?.metadata;
        let mut title = match member.volume(library) {
            Some(n) => format!("{n}. {}", m.title),
            None => m.title.clone(),
        };
        if !m.author.is_empty() {
            title.push_str(" - ");
            title.push_str(&m.author);
        }
        Some((
            title,
            if delete {
                Command::DeleteBook(member.book)
            } else {
                Command::Book(member.book)
            },
        ))
    }
}

impl ReaderUi {
    // Editing can remove the current group or insert another one before it.
    // Follow the book, keeping its original group when it still belongs there.
    pub(super) fn refresh_genre_selection(&mut self, book: usize, reader: &Reader) {
        if let Some(old) = self.book_list.genre.take() {
            let label = library_key(&old.label);
            self.book_list.genre = self
                .book_list
                .collect_groups(&self.library, Kind::Genres, self.language)
                .into_iter()
                .find(|g| library_key(&g.label) == label);
            self.book_list.sort(&self.library, reader);
            if self.panel == Some(Panel::Books) {
                self.selected = self
                    .book_list
                    .order
                    .iter()
                    .position(|&i| i == book)
                    .unwrap_or_else(|| {
                        self.selected
                            .min(self.book_list.order.len().saturating_sub(1))
                    });
            }
        }
        let Some(Panel::Members(Kind::Genres, previous)) = self.panel else {
            return;
        };
        let old_label = self.groups.get(previous).map(|g| g.label.as_str());
        let updated = self
            .book_list
            .groups(&self.library, Kind::Genres, self.language);
        let position = updated
            .iter()
            .enumerate()
            .filter_map(|(i, group)| {
                let row = group.members.iter().position(|m| m.book == book)?;
                Some((Some(group.label.as_str()) != old_label, i, row))
            })
            .min();
        self.groups = updated;
        if let Some((_, i, row)) = position {
            self.panel = Some(Panel::Members(Kind::Genres, i));
            self.selected = row;
            if let Some((_, selected)) = self
                .remembered
                .iter_mut()
                .find(|(p, _)| *p == Panel::Groups(Kind::Genres))
            {
                *selected = i;
            }
        }
    }

    // A book with several genres still counts just once. The last group
    // contains all and only untagged books, so redraws need no catalog scan.
    pub(super) fn genre_counts(&self) -> (usize, usize) {
        let untagged = self
            .groups
            .last()
            .filter(|g| g.label == missing_genre(self.language))
            .map_or(0, |g| g.members.len());
        (
            self.library.entries.len().saturating_sub(untagged),
            untagged,
        )
    }

    pub(super) fn prepare_shelf(&mut self, panel: Panel) {
        match panel {
            Panel::Filter(kind) => {
                self.book_list
                    .prepare_choices(&self.library, kind, self.language)
            }
            Panel::Groups(kind) | Panel::Members(kind, _) => {
                self.groups = self.book_list.groups(&self.library, kind, self.language);
            }
            Panel::Delete => {
                // Stock files from the rest of the card are read-only. Keep
                // original entry indices for the subsequent confirmation.
                self.results.clear();
                if let Some((root, _)) = &self.scan_root {
                    let root = root.canonicalize().unwrap_or_else(|_| root.clone());
                    self.results.extend(
                        self.library
                            .entries
                            .iter()
                            .enumerate()
                            .filter_map(|(i, e)| e.path.starts_with(&root).then_some(i)),
                    );
                }
            }
            Panel::Results => {
                let query = library_key(&self.query);
                let matches = |&i: &usize| self.library.entries[i].matches_key(&query);
                self.results =
                    if self.book_list.search_from_list && self.book_list.has_order(&self.library) {
                        self.book_list
                            .order
                            .iter()
                            .copied()
                            .filter(matches)
                            .collect()
                    } else {
                        (0..self.library.entries.len()).filter(matches).collect()
                    };
            }
            _ => {}
        }
    }
    pub(super) fn rows(&self, reader: &Reader) -> Menu<'_> {
        match self.panel {
            Some(Panel::Catalog) => Menu::Catalog(&self.catalog_rows),
            Some(Panel::Filter(_)) => Menu::Filter(&self.book_list.choices),
            Some(Panel::Groups(kind)) => Menu::Groups(kind, &self.groups),
            Some(Panel::Members(_, i)) => Menu::Members(&self.library, self.groups.get(i)),
            Some(Panel::Books) if self.book_list.has_order(&self.library) => {
                Menu::Selection(&self.library, Cow::Borrowed(&self.book_list.order))
            }
            Some(Panel::Books) => Menu::Books(&self.library),
            Some(Panel::Delete) => Menu::Delete(&self.library, &self.results),
            Some(Panel::Results) => Menu::Selection(&self.library, Cow::Borrowed(&self.results)),
            Some(Panel::Recent | Panel::Folder(_)) => {
                let mut indices: Vec<_> = self
                    .library
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| match self.panel {
                        Some(Panel::Recent) => reader.state.books.contains_key(&e.metadata.id),
                        Some(Panel::Folder(index)) => self
                            .folders
                            .get(index)
                            .is_some_and(|folder| e.path.parent() == Some(folder.as_path())),
                        _ => true,
                    })
                    .map(|(i, _)| i)
                    .collect();
                if matches!(self.panel, Some(Panel::Recent)) {
                    indices.sort_by_key(|i| {
                        std::cmp::Reverse(
                            reader.state.books[&self.library.entries[*i].metadata.id].last_opened,
                        )
                    });
                }
                Menu::Selection(&self.library, Cow::Owned(indices))
            }
            _ => Menu::Fixed(self.fixed_entries(reader)),
        }
    }

    #[cfg(test)]
    pub(super) fn entries(&self, reader: &Reader) -> Vec<Row> {
        let menu = self.rows(reader);
        (0..menu.len()).filter_map(|i| menu.get(i)).collect()
    }
}

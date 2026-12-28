//! Transactional catalog navigation with bounded URL history.
use crate::{Catalog, Link, Publication};

pub const MAX_HISTORY: usize = 16;
const LISTING_BYTES: usize = 1024 * 1024;
const MAX_PAGES: usize = 64;

pub struct Browser {
    current: Catalog,
    history: std::collections::VecDeque<String>,
    pages: Vec<String>,
}

pub struct Destination<'a> {
    pub label: &'a str,
    /// Facet or group this link belongs to, if present.
    pub section: Option<&'a str>,
    pub source: &'a str,
    /// Moves within or out of the current listing rather than into a section.
    pub paging: bool,
}

/// Feed-level relations offered as destinations, with their labels.
const PAGING: [(&str, &str); 6] = [
    ("next", "Next page"),
    ("previous", "Previous page"),
    ("first", "First page"),
    ("last", "Last page"),
    ("up", "Up"),
    ("start", "Catalog home"),
];

pub(crate) fn is_feed_type(media: &str) -> bool {
    let kind = media.split(';').next().unwrap_or_default().trim();
    [
        "application/atom+xml",
        "application/opds+json",
        "application/opds-publication+json",
        "application/json",
    ]
    .iter()
    .any(|t| kind.eq_ignore_ascii_case(t))
}

/// The address of a link that leads to another feed this crate can read.
fn feed(link: &Link) -> Option<&str> {
    if link.templated || link.indirect || link.is_acquisition() {
        return None;
    }
    if link.media_type.as_deref().is_some_and(|t| !is_feed_type(t)) {
        return None;
    }
    link.resolved.as_deref()
}

impl Browser {
    pub fn new(current: Catalog) -> Self {
        Self {
            current,
            history: Default::default(),
            pages: Vec::new(),
        }
    }
    pub fn into_current(self) -> Catalog {
        self.current
    }
    pub fn current(&self) -> &Catalog {
        &self.current
    }
    pub fn back_source(&self) -> Option<&str> {
        self.history.back().map(String::as_str)
    }
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// The loader must return a validated feed. Failed loads leave all state intact.
    pub fn follow<E>(
        &mut self,
        source: &str,
        load: impl FnOnce(&str) -> Result<Catalog, E>,
    ) -> Result<(), E> {
        let next = load(source)?;
        if next.source != self.current.source {
            if self.history.len() == MAX_HISTORY {
                self.history.pop_front();
            }
            self.history.push_back(self.current.source.clone());
        }
        self.pages.clear();
        self.current = next;
        Ok(())
    }
    /// History retains URLs only; back navigation fetches the feed again.
    pub fn back<E>(&mut self, load: impl FnOnce(&str) -> Result<Catalog, E>) -> Result<bool, E> {
        let Some(source) = self.history.back() else {
            return Ok(false);
        };
        let previous = load(source)?;
        self.history.pop_back();
        self.pages.clear();
        self.current = previous;
        Ok(true)
    }
    pub fn publications(&self) -> impl Iterator<Item = &Publication> {
        self.current
            .publications
            .iter()
            .chain(self.current.groups.iter().flat_map(|g| &g.publications))
    }
    pub fn searches(&self) -> impl Iterator<Item = &Link> {
        let searches = self.current.links.iter().filter(|l| l.is_search());
        // Many OPDS 1 servers offer both an OpenSearch description and the
        // template itself. A direct search avoids a second HTTP request.
        let direct = searches.clone().any(|l| l.templated);
        searches.filter(move |l| !direct || l.templated)
    }
    pub fn search(&self, index: usize, query: &str) -> crate::Result<crate::search::Search> {
        self.searches()
            .nth(index)
            .ok_or(crate::Error::Field("search number"))?
            .search(&self.current.source, query)
    }
    /// The next page of this listing.
    pub fn continuation(&self) -> Option<&str> {
        self.current
            .links
            .iter()
            .filter(|l| l.has_relation("next"))
            .filter_map(feed)
            .find(|url| *url != self.current.source && !self.pages.iter().any(|p| p == *url))
    }

    /// Larger listings can still be followed one page at a time.
    pub fn can_append(&self, page: &Catalog) -> bool {
        self.pages.len() < MAX_PAGES
            && self.current.estimated_bytes()
                + page.estimated_bytes()
                + self.pages.iter().map(String::capacity).sum::<usize>()
                <= LISTING_BYTES
    }

    /// Adds the next page's entries to this listing and adopts its
    /// continuation. A page without entries ends the listing.
    pub fn append(&mut self, page: Catalog) -> bool {
        if !self.can_append(&page) {
            return false;
        }
        self.current.links.retain(|link| !link.has_relation("next"));
        if page.source == self.current.source
            || self.pages.contains(&page.source)
            || (page.navigation.is_empty()
                && page.publications.is_empty()
                && page.groups.is_empty())
        {
            return false;
        }
        self.pages.push(page.source);
        self.current.navigation.reserve_exact(page.navigation.len());
        self.current.navigation.extend(page.navigation);
        self.current
            .publications
            .reserve_exact(page.publications.len());
        self.current.publications.extend(page.publications);
        self.current.groups.reserve_exact(page.groups.len());
        self.current.groups.extend(page.groups);
        let next = page.links.into_iter().find(|l| {
            l.has_relation("next")
                && feed(l).is_some_and(|url| {
                    url != self.current.source && !self.pages.iter().any(|p| p == url)
                })
        });
        self.current.links.extend(next);
        true
    }
    /// Sections first, then paging links that lead somewhere else.
    pub fn destinations(&self) -> Vec<Destination<'_>> {
        let sections = self
            .current
            .navigation
            .iter()
            .map(|l| (l, None))
            .chain(self.current.groups.iter().flat_map(|g| {
                g.navigation
                    .iter()
                    .map(move |l| (l, Some(g.title.as_str())))
            }))
            .chain(
                self.current
                    .facets
                    .iter()
                    .flat_map(|f| f.links.iter().map(move |l| (l, Some(f.title.as_str())))),
            )
            .chain(
                self.current
                    .groups
                    .iter()
                    .flat_map(|g| g.links.iter().map(move |l| (l, Some(g.title.as_str())))),
            )
            .filter_map(|(link, section)| {
                let source = feed(link)?;
                if section.is_some() && source == self.current.source {
                    return None;
                }
                Some(Destination {
                    label: link.title.as_deref().or(section).unwrap_or_else(|| {
                        link.relations
                            .first()
                            .map(String::as_str)
                            .unwrap_or("Catalog")
                    }),
                    section,
                    source,
                    paging: false,
                })
            });
        let paging = PAGING.iter().filter_map(|(relation, label)| {
            let link = self
                .current
                .links
                .iter()
                .find(|link| link.has_relation(relation))?;
            let source = feed(link)?;
            // A link back to the page being shown is not a destination.
            (source != self.current.source).then_some(Destination {
                label: link.title.as_deref().unwrap_or(label),
                source,
                section: None,
                paging: true,
            })
        });
        sections.chain(paging).collect()
    }
}

//! Approximate retained catalog size, so Picco can bound cached listings
//! independently of the count and size of the network responses.
use crate::{Catalog, Link, Publication};

fn entries<T>(items: &Vec<T>, nested: impl Fn(&T) -> usize) -> usize {
    items.capacity() * size_of::<T>() + items.iter().map(nested).sum::<usize>()
}

fn optional(value: &Option<String>) -> usize {
    value.as_ref().map_or(0, String::capacity)
}

fn link_bytes(link: &Link) -> usize {
    link.href.capacity()
        + optional(&link.resolved)
        + optional(&link.title)
        + optional(&link.media_type)
        + entries(&link.relations, String::capacity)
}

fn publication_bytes(book: &Publication) -> usize {
    book.title.capacity()
        + optional(&book.identifier)
        + entries(&book.authors, String::capacity)
        + entries(&book.links, link_bytes)
        + entries(&book.images, link_bytes)
}

impl Catalog {
    /// Inline storage plus allocated string and vector capacities. Does not
    /// include allocator overhead or temporary decoding buffers.
    pub fn estimated_bytes(&self) -> usize {
        size_of::<Self>()
            + self.source.capacity()
            + self.title.capacity()
            + entries(&self.links, link_bytes)
            + entries(&self.navigation, link_bytes)
            + entries(&self.publications, publication_bytes)
            + entries(&self.groups, |group| {
                group.title.capacity()
                    + entries(&group.links, link_bytes)
                    + entries(&group.navigation, link_bytes)
                    + entries(&group.publications, publication_bytes)
            })
            + entries(&self.facets, |facet| {
                facet.title.capacity() + entries(&facet.links, link_bytes)
            })
    }
}

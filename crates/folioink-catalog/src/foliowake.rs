//! Native Foliowake API projected into the same bounded browser as OPDS.
//! No links supplied by the server are followed. A guest reads online
//! without ever being offered the API's protected download endpoint.
use crate::{
    Catalog, Error, Link, Publication,
    auth::BasicAuth,
    deadline::Limit,
    http::{self, Transport},
    search::Search,
};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    io::Write,
    sync::{Arc, atomic::AtomicBool},
};
use url::{Position, Url};

mod session;
pub use session::{ReaderNote, ReaderPage, fetch_reader, reader_request};

const BOOKS: &str = "/api/v1/books";
const AUTHORS: &str = "/api/v1/authors";
const SERIES: &str = "/api/v1/series";
const FACETS: &str = "/api/v1/facets";
const PAGE: usize = 16;

pub(crate) fn parse_url(source: &str) -> crate::Result<Url> {
    let url = crate::web_url(None, source)?;
    if url.port_or_known_default() == Some(0) {
        return Err(Error::Url);
    }
    Ok(url)
}

/// Accept the home server URL, a browser's library link or the v1 API root.
/// Never persist a query or a profile token in a catalog address.
pub fn normalize(source: &str) -> crate::Result<String> {
    let mut url = parse_url(source.trim())?;
    if !matches!(url.path().trim_end_matches('/'), "" | "/api/v1" | BOOKS)
        || url.query().is_some()
        || !matches!(url.fragment(), None | Some("" | "library"))
    {
        return Err(Error::Url);
    }
    url.set_fragment(None);
    url.set_path("/");
    Ok(url.into())
}

fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn book_action(url: &Url, action: &str) -> bool {
    url.path()
        .strip_prefix("/api/v1/books/")
        .and_then(|p| p.split_once('/'))
        .is_some_and(|(id, op)| valid_id(id) && op == action)
}

pub(crate) fn is_download(url: &Url) -> bool {
    url.query().is_none() && book_action(url, "download")
}

fn request<T: DeserializeOwned>(
    transport: &mut impl Transport,
    method: &str,
    url: &Url,
    limit: Limit,
    cancelled: Arc<AtomicBool>,
    auth: Option<&BasicAuth>,
    language: Language,
) -> Result<T, http::Error> {
    if url.fragment().is_some()
        || url.as_str().len() > 4096
        || !url.path().starts_with("/api/v1/")
        || !match method {
            "GET" => true,
            "POST" => url.query().is_none() && book_action(url, "open"),
            "DELETE" => {
                url.query().is_none()
                    && url
                        .path()
                        .strip_prefix("/api/v1/reader/")
                        .is_some_and(valid_id)
            }
            _ => false,
        }
    {
        return Err(Error::Url.into());
    }
    let header = auth
        .map(|a| {
            a.header_for(url)
                .filter(|_| a.is_foliowake())
                .ok_or(Error::Url)
        })
        .transpose()?;
    http::check(limit, &cancelled)?;
    let mut stream = transport.connect(url, limit, cancelled.clone())?;
    http::check(limit, &cancelled)?;
    let target = &url[Position::BeforePath..Position::AfterQuery];
    let authority = &url[Position::BeforeHost..Position::AfterPort];
    let locale = language.code();
    // The guest server requires this client marker for open and close.
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {authority}\r\nUser-Agent: folioink\r\nAccept: application/json\r\nAccept-Language: {locale}\r\nAccept-Encoding: identity\r\nX-LibreShelf-Client: web\r\nConnection: close\r\n"
    )?;
    if let Some(value) = header {
        write!(stream, "Authorization: {value}\r\n")?;
    }
    stream.write_all(match method {
        "POST" => b"Content-Type: application/json\r\nContent-Length: 2\r\n\r\n{}",
        "DELETE" => b"Content-Length: 0\r\n\r\n",
        _ => b"\r\n",
    })?;
    stream.flush()?;
    let (status, bytes) =
        http::read_json_response(stream, crate::MAX_FEED_BYTES, limit, &cancelled)?;
    if status != 200 {
        return Err(http::Error::Status(status));
    }
    // Avoid including a server-supplied excerpt in an error message.
    let value = serde_json::from_slice(&bytes).map_err(|_| Error::Field("Foliowake JSON"))?;
    http::check(limit, &cancelled)?;
    Ok(value)
}

// Bound records while decoding, before a short JSON array can expand into
// thousands of empty structs on the device. Unknown record fields (notably
// file locations, state and cover metadata) are skipped by serde.
fn bounded<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>, const N: usize>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    struct List<T, const N: usize>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const N: usize> serde::de::Visitor<'de> for List<T, N> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a bounded list")
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while let Some(item) = seq.next_element()? {
                if items.len() == N {
                    return Err(serde::de::Error::custom("too many items"));
                }
                items.push(item);
            }
            Ok(items)
        }
    }
    d.deserialize_any(List::<T, N>(std::marker::PhantomData))
}

#[derive(Deserialize)]
struct Page<T> {
    #[serde(
        bound(deserialize = "T: Deserialize<'de>"),
        deserialize_with = "bounded::<_, _, 17>"
    )]
    items: Vec<T>,
}

#[derive(Deserialize)]
struct Book {
    id: String,
    format: String,
    metadata: Metadata,
}

#[derive(Deserialize)]
struct Metadata {
    title: String,
    #[serde(default, deserialize_with = "bounded::<_, _, 64>")]
    authors: Vec<String>,
    #[serde(default, deserialize_with = "bounded::<_, _, 64>")]
    genres: Vec<String>,
    #[serde(default)]
    series: String,
    #[serde(default)]
    series_number: String,
    #[serde(default)]
    series_index: f64,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    count: u64,
    #[serde(default)]
    author: String,
    #[serde(default)]
    language: String,
}

#[derive(Deserialize)]
struct Facet {
    value: String,
    label: String,
    count: u64,
}

#[derive(Deserialize)]
struct Facets {
    #[serde(default, deserialize_with = "bounded::<_, _, 1024>")]
    genres: Vec<Facet>,
    #[serde(default, deserialize_with = "bounded::<_, _, 512>")]
    languages: Vec<Facet>,
    #[serde(default, deserialize_with = "bounded::<_, _, 256>")]
    sources: Vec<Facet>,
}

fn mime(format: &str) -> Option<&'static str> {
    Some(match format {
        "epub" => "application/epub+zip",
        "fb2" => "application/x-fictionbook+xml",
        "txt" => "text/plain",
        _ => return None,
    })
}

fn label(value: &str) -> String {
    value
        .trim()
        .chars()
        .take(180)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn at(base: &Url, path: &str) -> Url {
    let mut url = base.clone();
    url.set_query(None);
    url.set_path(path);
    url
}

fn link(url: Url, title: String, relation: &str) -> Link {
    Link {
        href: url[Position::BeforePath..].into(),
        resolved: Some(url.into()),
        title: Some(title),
        media_type: Some("application/json".into()),
        relations: vec![relation.into()],
        templated: false,
        indirect: false,
    }
}

struct View {
    catalog: Catalog,
    base: Url,
    language: Language,
    profile: bool,
}

fn param(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

fn without(url: &Url, remove: &[&str]) -> Url {
    let mut next = url.clone();
    next.set_query(None);
    next.query_pairs_mut().extend_pairs(
        url.query_pairs()
            .filter(|(k, _)| !remove.contains(&k.as_ref())),
    );
    next
}

impl View {
    fn tr3(&self, ru: &'static str, en: &'static str, kk: &'static str) -> &'static str {
        self.language.tr(ru, en, kk)
    }

    fn nav(&mut self, url: Url, title: impl Into<String>) {
        if url.as_str().len() <= 4096 {
            self.catalog
                .navigation
                .push(link(url, title.into(), "subsection"));
        }
    }

    fn filtered(&mut self, name: &str, value: &str, title: String) {
        let mut books = at(&self.base, BOOKS);
        books.query_pairs_mut().append_pair(name, value);
        self.nav(books, title);
    }

    fn search(&mut self, page: &Url, title: &str) {
        let url = without(page, &["offset", "q"]);
        let mut search = link(url, title.to_owned(), "search");
        search.templated = true;
        search.resolved = None;
        search.href.push_str(if search.href.ends_with('?') {
            "q={searchTerms}"
        } else {
            "&q={searchTerms}"
        });
        self.catalog.links.push(search);
    }

    fn home(&mut self) {
        self.nav(
            at(&self.base, BOOKS),
            self.tr3("По названию", "By title", "Атауы бойынша"),
        );
        if self.profile {
            self.nav(
                at(&self.base, AUTHORS),
                self.tr3("Авторы", "Authors", "Авторлар"),
            );
            self.nav(
                at(&self.base, SERIES),
                self.tr3("Серии", "Series", "Сериялар"),
            );
        }
        for (key, title) in [
            ("genre", self.tr3("Жанры", "Genres", "Жанрлар")),
            ("language", self.tr3("Языки", "Languages", "Тілдер")),
            ("source_id", self.tr3("Источники", "Sources", "Дереккөздер")),
        ] {
            let mut url = at(&self.base, FACETS);
            url.query_pairs_mut().append_pair("field", key);
            self.nav(url, title);
        }
        if self.profile {
            self.filtered(
                "status",
                "reading",
                self.tr3("Сейчас читаю", "Reading", "Қазір оқып жүрмін")
                    .into(),
            );
            self.filtered(
                "favorite",
                "true",
                self.tr3("Избранное", "Favorites", "Таңдаулы").into(),
            );
        }
    }

    fn book(&mut self, book: Book, id: &str) -> crate::Result<()> {
        let media = mime(&book.format).ok_or(Error::Field("Foliowake format"))?;
        if book.id != id {
            return Err(Error::Field("Foliowake book ID"));
        }
        let metadata = book.metadata;
        let title = label(&metadata.title);
        self.catalog.title = title.clone();
        let resource = |action: &str| format!("{BOOKS}/{id}/{action}");
        self.nav(
            at(&self.base, &resource("open")),
            self.tr3("Читать онлайн", "Read online", "Онлайн оқу"),
        );
        if !metadata.description.trim().is_empty() {
            self.nav(
                at(&self.base, &resource("description")),
                self.tr3("Аннотация", "Description", "Сипаттама"),
            );
        }
        self.nav(
            at(&self.base, &resource("excerpt")),
            self.tr3("Отрывок", "Excerpt", "Үзінді"),
        );
        if !metadata.series.is_empty() {
            self.filtered(
                "series",
                &metadata.series,
                format!(
                    "{}\n{}",
                    self.tr3("Вся серия", "Entire series", "Барлық серия"),
                    label(&metadata.series)
                ),
            );
        }
        for author in &metadata.authors {
            self.filtered(
                "author",
                author,
                format!(
                    "{}\n{}",
                    self.tr3("Книги автора", "By this author", "Автордың кітаптары"),
                    label(author)
                ),
            );
        }
        for genre in metadata.genres {
            self.filtered(
                "genre",
                &genre,
                format!("{}\n{}", self.tr3("Жанр", "Genre", "Жанр"), label(&genre)),
            );
        }
        if self.profile {
            let mut download = link(
                at(&self.base, &resource("download")),
                self.tr3("Скачать", "Download", "Жүктеу").into(),
                "download",
            );
            download.media_type = Some(media.into());
            self.catalog.publications.push(Publication {
                title,
                identifier: Some(id.into()),
                authors: metadata.authors.iter().map(|a| label(a)).collect(),
                links: vec![download],
                images: Vec::new(),
            });
        }
        Ok(())
    }

    fn books(&mut self, page: Page<Book>) {
        for book in page.items.into_iter().take(PAGE) {
            if !valid_id(&book.id) || mime(&book.format).is_none() {
                continue;
            }
            let m = book.metadata;
            let volume = if !m.series_number.is_empty() {
                label(&m.series_number)
            } else if m.series_index > 0.0 {
                m.series_index.to_string()
            } else {
                String::new()
            };
            let mut title = label(&m.title);
            if !volume.is_empty() && !m.series.is_empty() {
                title = format!("{volume} · {title}");
            }
            let mut details = m.authors.first().map(|s| label(s)).unwrap_or_default();
            if !m.series.is_empty() {
                if !details.is_empty() {
                    details.push_str(" · ");
                }
                details.push_str(&label(&m.series));
            }
            if !details.is_empty() {
                title.push('\n');
                title.push_str(&details);
            }
            self.nav(at(&self.base, &format!("{BOOKS}/{}", book.id)), title);
        }
    }

    fn bibliography(&mut self, page: Page<Entry>) {
        let series = self.base.path() == SERIES;
        for item in page.items.into_iter().take(PAGE) {
            let mut url = at(&self.base, BOOKS);
            let mut title = format!("{} · {}", label(&item.name), item.count);
            if series {
                url.query_pairs_mut()
                    .append_pair("series", &item.name)
                    .append_pair("series_author", &item.author)
                    .append_pair("series_language", &item.language);
                if !item.author.is_empty() {
                    title.push('\n');
                    title.push_str(&label(&item.author));
                }
            } else {
                url.query_pairs_mut().append_pair("author", &item.name);
            }
            self.nav(url, title);
        }
    }

    fn facets(&mut self, data: Facets) -> crate::Result<()> {
        let key = param(&self.base, "field").ok_or(Error::Url)?;
        let (title, items) = match key.as_str() {
            "genre" => (self.tr3("Жанры", "Genres", "Жанрлар"), data.genres),
            "language" => (self.tr3("Языки", "Languages", "Тілдер"), data.languages),
            "source_id" => (
                self.tr3("Источники", "Sources", "Дереккөздер"),
                data.sources,
            ),
            _ => return Err(Error::Url),
        };
        self.catalog.title = title.into();
        for item in items {
            if item.count > 0 && !item.value.is_empty() {
                let name = if item.label.is_empty() {
                    &item.value
                } else {
                    &item.label
                };
                self.filtered(
                    &key,
                    &item.value,
                    format!("{} · {}", label(name), item.count),
                );
            }
        }
        Ok(())
    }
}

pub use crate::http::Language;
impl Language {
    fn tr(self, ru: &'static str, en: &'static str, kk: &'static str) -> &'static str {
        match self {
            Self::English => en,
            Self::Russian => ru,
            Self::Kazakh => kk,
        }
    }
}
// Preserve the original boolean language selector for existing clients.
impl From<bool> for Language {
    fn from(ru: bool) -> Self {
        if ru { Self::Russian } else { Self::English }
    }
}

/// Fetch a single listing, facet or book. Request one lookahead record in
/// place of a potentially costly COUNT over a large INPX collection.
pub fn fetch_search(
    transport: &mut impl Transport,
    search: &Search,
    limit: Limit,
    cancelled: Arc<AtomicBool>,
    auth: Option<&BasicAuth>,
    language: impl Into<Language>,
) -> Result<Catalog, http::Error> {
    let Search::Feed(source) = search else {
        return Err(Error::Url.into());
    };
    let base = parse_url(source)?;
    if base.fragment().is_some() {
        return Err(Error::Url.into());
    }
    let language = language.into();
    let mut view = View {
        catalog: Catalog {
            source: source.clone(),
            title: "FolioWake".into(),
            links: Vec::new(),
            navigation: Vec::new(),
            publications: Vec::new(),
            groups: Vec::new(),
            facets: Vec::new(),
        },
        base: base.clone(),
        language,
        profile: auth.is_some(),
    };
    let endpoint = base.path();
    if endpoint == FACETS {
        let data = request(
            transport,
            "GET",
            &at(&base, FACETS),
            limit,
            cancelled,
            auth,
            language,
        )?;
        view.facets(data)?;
    } else if let Some(id) = endpoint.strip_prefix("/api/v1/books/") {
        if !valid_id(id) || base.query().is_some() {
            return Err(Error::Url.into());
        }
        let data = request(transport, "GET", &base, limit, cancelled, auth, language)?;
        view.book(data, id)?;
    } else {
        let home = endpoint == "/";
        let books = home || endpoint == BOOKS;
        if !books && (!view.profile || !matches!(endpoint, AUTHORS | SERIES)) {
            return Err(Error::Url.into());
        }
        if !base.query_pairs().all(|(key, _)| {
            matches!(
                key.as_ref(),
                "q" | "offset"
                    | "genre"
                    | "language"
                    | "source_id"
                    | "author"
                    | "series"
                    | "series_author"
                    | "series_language"
                    | "favorite"
                    | "status"
                    | "sort"
            )
        }) {
            return Err(Error::Url.into());
        }
        let offset =
            param(&base, "offset").map_or(Ok(0u32), |s| s.parse().map_err(|_| Error::Url))?;
        let mut page = base.clone();
        if home {
            page.set_path(BOOKS);
            page.query_pairs_mut().append_pair("sort", "added");
            view.home();
        }
        let search_title = match endpoint {
            AUTHORS => view.tr3("Поиск автора", "Search authors", "Авторды іздеу"),
            SERIES => view.tr3("Поиск серии", "Search series", "Серияны іздеу"),
            _ => view.tr3("Поиск книг", "Search books", "Кітап іздеу"),
        };
        view.search(&page, search_title);
        if !home {
            view.catalog.title = ["q", "series", "author", "genre", "language"]
                .into_iter()
                .find_map(|key| param(&page, key))
                .map(|s| label(&s))
                .unwrap_or_else(|| {
                    match endpoint {
                        AUTHORS => view.tr3("Авторы", "Authors", "Авторлар"),
                        SERIES => view.tr3("Серии", "Series", "Сериялар"),
                        _ => view.tr3("Книги", "Books", "Кітаптар"),
                    }
                    .to_owned()
                });
        }
        let mut query = page.clone();
        if param(&query, "sort").is_none() && books {
            let sort = if param(&query, "series").is_some() {
                "series"
            } else {
                "title"
            };
            query.query_pairs_mut().append_pair("sort", sort);
        }
        if books {
            query.query_pairs_mut().append_pair("count", "false");
        }
        query
            .query_pairs_mut()
            .append_pair("limit", &(PAGE + 1).to_string())
            .append_pair("format", "epub")
            .append_pair("format", "fb2")
            .append_pair("format", "txt");
        let more = if books {
            let data: Page<Book> =
                request(transport, "GET", &query, limit, cancelled, auth, language)?;
            let more = data.items.len() > PAGE;
            view.books(data);
            more
        } else {
            let data: Page<Entry> =
                request(transport, "GET", &query, limit, cancelled, auth, language)?;
            let more = data.items.len() > PAGE;
            view.bibliography(data);
            more
        };
        if more {
            let mut next = without(&page, &["offset"]);
            next.query_pairs_mut().append_pair(
                "offset",
                &offset
                    .checked_add(PAGE as u32)
                    .ok_or(Error::Url)?
                    .to_string(),
            );
            view.catalog.links.push(link(
                next,
                view.tr3("Дальше", "Next page", "Келесі бет").into(),
                "next",
            ));
        }
    }
    if view.catalog.estimated_bytes() > crate::MAX_FEED_BYTES {
        return Err(Error::Limit("Foliowake catalog").into());
    }
    Ok(view.catalog)
}

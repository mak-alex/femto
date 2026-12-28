use folioink_catalog::{
    BookFormat, Catalog,
    auth::BasicAuth,
    browser::Browser,
    deadline::Limit,
    foliowake,
    http::{self, Transport, Url},
    search::Search,
};
use serde_json::{Value, json};
use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex, atomic::AtomicBool},
};

const ROOT: &str = "http://shelf.example:17410/";
const TLS: &str = "https://shelf.example:17411/";
const ID: &str = "b1";

struct Response {
    data: Cursor<Vec<u8>>,
    request: Arc<Mutex<Vec<u8>>>,
}
impl Read for Response {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        self.data.read(dst)
    }
}
impl Write for Response {
    fn write(&mut self, src: &[u8]) -> io::Result<usize> {
        self.request.lock().unwrap().extend(src);
        Ok(src.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct Server {
    request: Arc<Mutex<Vec<u8>>>,
    reply: Option<String>,
    url: Option<Url>,
}

impl Transport for Server {
    fn connect(
        &mut self,
        url: &Url,
        _: Limit,
        _: Arc<AtomicBool>,
    ) -> io::Result<Box<dyn http::Stream>> {
        self.url = Some(url.clone());
        self.request = Arc::default();
        let response = self.reply.take().expect("unexpected connection");
        Ok(Box::new(Response {
            data: Cursor::new(response.into_bytes()),
            request: self.request.clone(),
        }))
    }
}

impl Server {
    fn request(&self) -> String {
        String::from_utf8(self.request.lock().unwrap().clone()).unwrap()
    }
    fn query(&self, name: &str) -> Vec<String> {
        self.url
            .as_ref()
            .unwrap()
            .query_pairs()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
            .collect()
    }
    fn json(
        &mut self,
        source: &str,
        auth: Option<&BasicAuth>,
        reply: Value,
    ) -> Result<Catalog, http::Error> {
        self.reply = Some(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nConnection: close\r\n\r\n{reply}"
        ));
        foliowake::fetch_search(
            self,
            &Search::Feed(source.into()),
            Limit::SILENCE,
            Arc::default(),
            auth,
            true,
        )
    }
}

fn book(id: &str) -> Value {
    json!({"id":id, "format":"fb2", "metadata":{"title":"Очерк", "authors":["А. Тест & Ко"],
          "series":"Книги + 1", "series_index":2, "genres":["sf"], "description":"Небольшой рассказ."}})
}

#[test]
fn normalizes_browser_links_not_secrets_or_unrelated_endpoints() {
    for tail in ["", "#library", "api/v1/", "api/v1/books"] {
        assert_eq!(
            foliowake::normalize(&format!("{ROOT}{tail}")).unwrap(),
            ROOT
        );
    }
    for bad in [
        "https://shelf.example/?key=secret",
        "https://me:secret@shelf.example/",
        "http://shelf.example/opds",
        "http://shelf.example:0/",
        "file:///books",
        "https://shelf.example/#secret",
        "https://shelf.example/api/v1/backup",
    ] {
        assert!(foliowake::normalize(bad).is_err());
    }
}

#[test]
fn interface_language_is_sent_to_foliowake_and_content_is_preserved() {
    for (language, tag, search) in [
        (http::Language::Kazakh, "kk", "Атауы бойынша"),
        (http::Language::English, "en", "By title"),
        (http::Language::Russian, "ru", "По названию"),
    ] {
        let data = json!({"items":[book(ID)]});
        let mut server = Server {
            reply: Some(format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{data}"
            )),
            ..Server::default()
        };
        let catalog = foliowake::fetch_search(
            &mut server,
            &Search::Feed(ROOT.into()),
            Limit::SILENCE,
            Arc::default(),
            None,
            language,
        )
        .unwrap();
        assert!(
            server
                .request()
                .contains(&format!("\r\nAccept-Language: {tag}\r\n"))
        );
        assert_eq!(catalog.navigation[0].title.as_deref(), Some(search));
        assert!(
            catalog
                .navigation
                .iter()
                .any(|l| l.title.as_deref().is_some_and(|t| t.contains("Очерк")))
        );
    }
}

#[test]
fn guest_pages_are_bounded_and_encode_search_on_the_selected_shelf() {
    let mut server = Server::default();
    let books: Vec<_> = (1..=17).map(|n| book(&format!("b{n}"))).collect();
    let mut browser = Browser::new(server.json(ROOT, None, json!({"items":books})).unwrap());
    assert_eq!(server.query("count"), ["false"]);
    assert_eq!(server.query("limit"), ["17"]);
    assert_eq!(server.query("format"), ["epub", "fb2", "txt"]);
    assert!(!server.request().contains("Authorization:"));
    assert!(server.request().contains("Host: shelf.example:17410\r\n"));
    let book_rows: Vec<_> = browser
        .destinations()
        .into_iter()
        .filter(|d| d.source.contains("/api/v1/books/"))
        .collect();
    assert_eq!(book_rows.len(), 16);
    assert_eq!(book_rows[0].label, "2 · Очерк\nА. Тест & Ко · Книги + 1");
    let next = browser.continuation().unwrap();
    let second = server
        .json(next, None, json!({"items":[book("b17")]}))
        .unwrap();
    assert_eq!(server.query("offset"), ["16"]);
    assert!(browser.append(second));
    assert!(browser.continuation().is_none());
    let facets = browser
        .destinations()
        .into_iter()
        .find(|d| d.label == "Жанры")
        .unwrap();
    let genres = Browser::new(
        server
            .json(
                facets.source,
                None,
                json!({
                    "genres":[{"value":"fantasy & sci","count":30,"label":"Фантастика"}]
                }),
            )
            .unwrap(),
    );
    assert!(server.request().starts_with("GET /api/v1/facets HTTP/1.1"));
    let section = genres.destinations()[0].source;
    let shelf = Browser::new(server.json(section, None, json!({"items":[]})).unwrap());
    assert_eq!(server.query("genre"), ["fantasy & sci"]);
    let Search::Feed(search) = shelf.search(0, "Белый + /? &q=<>").unwrap() else {
        panic!()
    };
    let results = server.json(&search, None, json!({"items":[]})).unwrap();
    assert_eq!(results.title, "Белый + /? &q=<>");
    assert_eq!(server.query("q"), ["Белый + /? &q=<>"]);
    assert_eq!(server.query("genre"), ["fantasy & sci"]);
    assert!(server.query("offset").is_empty());
}

#[test]
fn guest_book_can_read_or_follow_related_works_but_never_download() {
    let mut server = Server::default();
    let source = format!("{ROOT}api/v1/books/{ID}");
    let card = Browser::new(server.json(&source, None, book(ID)).unwrap());
    assert!(card.publications().next().is_none());
    let routes = card.destinations();
    assert_eq!(
        routes
            .iter()
            .filter(|d| foliowake::reader_request(d.source))
            .count(),
        3
    );
    assert!(!routes.iter().any(|d| d.source.contains("/download")));
    let series = routes
        .iter()
        .find(|d| d.label.starts_with("Вся серия"))
        .unwrap();
    server
        .json(series.source, None, json!({"items":[]}))
        .unwrap();
    assert_eq!(server.query("sort"), ["series"]);
    assert_eq!(server.query("series"), ["Книги + 1"]);
    let author = routes
        .iter()
        .find(|d| d.label.starts_with("Книги автора"))
        .unwrap();
    server
        .json(author.source, None, json!({"items":[]}))
        .unwrap();
    assert_eq!(server.query("author"), ["А. Тест & Ко"]);
    assert!(server.json(&source, None, book("other")).is_err());
}

#[test]
fn first_page_exposes_authors_and_series_only_to_a_profile() {
    let mut server = Server::default();
    let auth = BasicAuth::foliowake(TLS, "synthetic.token-only").unwrap();
    let response = json!({"items":[]});
    let guest = server.json(ROOT, None, response.clone()).unwrap();
    assert!(
        guest
            .navigation
            .iter()
            .all(|link| !matches!(link.href.as_str(), "/api/v1/authors" | "/api/v1/series"))
    );
    let connected = server.json(TLS, Some(&auth), response).unwrap();
    let first: Vec<_> = connected
        .navigation
        .iter()
        .take(4)
        .map(|l| l.title.as_deref().unwrap())
        .collect();
    assert_eq!(first, ["По названию", "Авторы", "Серии", "Жанры"]);
}

#[test]
fn https_profile_has_scoped_series_and_authenticated_acquisition() {
    let mut server = Server::default();
    let auth = BasicAuth::foliowake(TLS, "synthetic.token-only").unwrap();
    let page=Browser::new(server.json(&format!("{TLS}api/v1/series"),Some(&auth),
        json!({"items":[{"name":"Сборник", "count":2, "author":"А. Тест", "language":"ru"}]})).unwrap());
    server
        .json(
            page.destinations()[0].source,
            Some(&auth),
            json!({"items":[]}),
        )
        .unwrap();
    assert_eq!(server.query("series_author"), ["А. Тест"]);
    assert_eq!(server.query("series_language"), ["ru"]);
    assert_eq!(server.query("sort"), ["series"]);
    let source = format!("{TLS}api/v1/books/{ID}");
    let card = server.json(&source, Some(&auth), book(ID)).unwrap();
    let (format, download) = card.publications[0].downloads().next().unwrap();
    assert_eq!(format, BookFormat::Fb2);
    assert_eq!(download, format!("{source}/download"));
    assert!(
        server
            .request()
            .contains("\r\nAuthorization: Bearer synthetic.token-only\r\n")
    );
    assert!(!format!("{auth:?} {card:?}").contains("synthetic.token-only"));
    server.reply = Some(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n\r\n<FictionBook/>".into(),
    );
    let mut body = Vec::new();
    http::download_book(
        &mut server,
        download,
        format,
        Limit::SILENCE,
        Arc::default(),
        Some(&auth),
        &mut body,
    )
    .unwrap();
    assert_eq!(body, b"<FictionBook/>");
    assert!(
        server
            .request()
            .contains("\r\nAuthorization: Bearer synthetic.token-only\r\n")
    );
}

#[test]
fn refuses_redirects_unsafe_paths_cross_origin_and_credentials_over_http() {
    let mut server = Server::default();
    assert!(BasicAuth::foliowake(ROOT, "secret").is_err());
    for bad in ["", "a\rb", "hello world", "a\nb", "тест"] {
        assert!(BasicAuth::foliowake(TLS, bad).is_err());
    }
    let auth = BasicAuth::foliowake(TLS, "synthetic").unwrap();
    for source in [
        "https://shelf.example/",
        "http://shelf.example:17411/",
        "https://other.example:17411/",
        "https://shelf.example:17411/api/v1/backup",
        "https://shelf.example:17411/api/v1/books/a%2Fb",
    ] {
        assert!(server.json(source, Some(&auth), json!({})).is_err());
        assert!(server.url.is_none());
        assert!(
            http::download_book(
                &mut server,
                source,
                BookFormat::Fb2,
                Limit::SILENCE,
                Arc::default(),
                Some(&auth),
                &mut Vec::new()
            )
            .is_err()
        );
        assert!(server.url.is_none());
    }
    let moved = "HTTP/1.1 302 Found\r\nLocation: https://other.example/new\r\n\r\n";
    server.reply = Some(moved.into());
    assert!(matches!(
        foliowake::fetch_search(
            &mut server,
            &Search::Feed(TLS.into()),
            Limit::SILENCE,
            Arc::default(),
            Some(&auth),
            false
        ),
        Err(http::Error::Status(302))
    ));
    server.reply = Some(moved.into());
    let download = format!("{TLS}api/v1/books/{ID}/download");
    assert!(matches!(
        http::download_book(
            &mut server,
            &download,
            BookFormat::Fb2,
            Limit::SILENCE,
            Arc::default(),
            Some(&auth),
            &mut Vec::new()
        ),
        Err(http::Error::Redirect)
    ));
}

#[test]
fn drops_bad_ids_unsupported_formats_and_oversized_replies() {
    let mut server = Server::default();
    let guest = server
        .json(
            ROOT,
            None,
            json!({"items":[book("../other"),book("a/b"),book("me?q=foo"),
        {"id":"pdf", "format":"pdf", "metadata":{"title":"test"}}]}),
        )
        .unwrap();
    assert!(
        !guest
            .navigation
            .iter()
            .any(|link| link.href.starts_with("/api/v1/books/"))
    );
    assert!(
        server
            .json(ROOT, None, json!({"items":vec![book(ID); 18]}))
            .is_err()
    );
    assert!(
        server
            .json(ROOT, None, json!({"items":[], "junk":" ".repeat(512*1024)}))
            .is_err()
    );
    let mut cancelled = Server::default();
    assert!(
        foliowake::fetch_search(
            &mut cancelled,
            &Search::Feed(ROOT.into()),
            Limit::SILENCE,
            Arc::new(AtomicBool::new(true)),
            None,
            false
        )
        .is_err()
    );
}

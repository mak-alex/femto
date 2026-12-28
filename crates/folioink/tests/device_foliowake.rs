//! Exercise the reader's network path without touching an SD card or a
//! user profile. The ignored smoke test requires a FolioWake LAN guest URL.
#![cfg(unix)]
#[path = "../src/host_http.rs"]
mod host_http;

use folioink_catalog::{
    browser::Browser,
    deadline::Limit,
    foliowake::{fetch_reader, fetch_search, normalize, reader_request},
    http,
    search::Search,
};
use host_http::HostTransport;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const BOOK: &str = "/api/v1/books/book-1";
const OPEN: &str = r#"{"id":"session-1","book_id":"book-1","chapter_count":2}"#;
const CLOSED: &str = r#"{"ok":true}"#;
const WAIT: Limit = Limit::Stall(Duration::from_secs(3));

/// Exactly one connection for each expected exchange. Closing the listener
/// after the final accept also makes unintended requests fail immediately.
fn serve(steps: Vec<(&'static str, &'static str)>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        for (line, reply) in steps {
            let start = Instant::now();
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(start.elapsed().as_secs() < 5, "missing request: {line}");
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut input = BufReader::new(&mut stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(input.read_line(&mut headers).unwrap() != 0);
                assert!(headers.len() < 8192);
            }
            assert_eq!(headers.lines().next().unwrap(), format!("{line} HTTP/1.1"));
            let headers = headers.to_ascii_lowercase();
            assert!(!headers.contains("authorization:"));
            if !line.starts_with("GET") {
                assert!(headers.contains("x-libreshelf-client: web\r\n"));
            }
            if headers.contains("content-length: 2\r\n") {
                let mut body = [0; 2];
                input.read_exact(&mut body).unwrap();
                assert_eq!(&body, b"{}");
            }
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
        }
    });
    (origin, handle)
}

fn read(source: &str) -> Result<folioink_catalog::foliowake::ReaderPage, http::Error> {
    fetch_reader(
        &mut HostTransport { endpoint: None },
        source,
        WAIT,
        Arc::default(),
        None,
        true,
    )
}

#[test]
fn chapters_use_fresh_sessions_and_close_before_delivery() {
    let (origin, server) = serve(vec![
        ("POST /api/v1/books/book-1/open", OPEN),
        (
            "GET /api/v1/reader/session-1/chapters/0?view=text-notes",
            r#"{"title":"Встреча","html":"<script>ignored</script>","blocks":[{"text":" Раз "},{"text":""},{"text":"Два"}]}"#,
        ),
        ("DELETE /api/v1/reader/session-1", CLOSED),
        (
            "POST /api/v1/books/book-1/open",
            r#"{"id":"session-2","book_id":"book-1","chapter_count":2}"#,
        ),
        (
            "GET /api/v1/reader/session-2/chapters/1?view=text-notes",
            r#"{"blocks":[{"text":"Конец"}]}"#,
        ),
        ("DELETE /api/v1/reader/session-2", CLOSED),
    ]);
    let open = format!("{origin}{BOOK}/open");
    let first = read(&open).unwrap();
    assert_eq!(first.text, "Раз\nДва");
    assert!(first.title.contains("Встреча"));
    assert!(first.prev.is_none());
    let next = first.next.unwrap();
    assert_eq!(next, format!("{open}?chapter=1"));
    let last = read(&next).unwrap();
    assert_eq!(last.text, "Конец");
    assert_eq!(last.prev.unwrap(), format!("{open}?chapter=0"));
    assert!(last.next.is_none());
    server.join().unwrap();
}

#[test]
fn failed_chapter_still_closes_its_session() {
    let (origin, server) = serve(vec![
        ("POST /api/v1/books/book-1/open", OPEN),
        (
            "GET /api/v1/reader/session-1/chapters/0?view=text-notes",
            r#"{"blocks":"bad"}"#,
        ),
        ("DELETE /api/v1/reader/session-1", CLOSED),
    ]);
    assert!(read(&format!("{origin}{BOOK}/open")).is_err());
    server.join().unwrap();
}

#[test]
fn description_and_excerpt_never_open_a_session() {
    let (origin, server) = serve(vec![
        (
            "GET /api/v1/books/book-1",
            r#"{"metadata":{"title":"Название","description":"Аннотация"}}"#,
        ),
        (
            "GET /api/v1/books/book-1/excerpt",
            r#"{"text":"Первая строка"}"#,
        ),
    ]);
    let book = format!("{origin}{BOOK}");
    assert_eq!(
        read(&format!("{book}/description")).unwrap().text,
        "Аннотация"
    );
    assert_eq!(
        read(&format!("{book}/excerpt")).unwrap().text,
        "Первая строка"
    );
    for other in [
        "open?chapter=-1",
        "open?chapter=1&other=0",
        "open/foo",
        "download",
        "state",
        "description?q=1",
    ] {
        assert!(!reader_request(&format!("{book}/{other}")));
    }
    assert!(!reader_request(&format!(
        "{origin}/api/v1/books/a%2Fb/open"
    )));
    server.join().unwrap();
}

#[test]
#[ignore = "uses the public guest catalog on the explicitly configured FolioWake LAN server"]
fn live_guest_reading() {
    let base = normalize(&std::env::var("FOLIOINK_FOLIOWAKE_URL").expect("set the LAN guest URL"))
        .unwrap();
    let query = std::env::var("FOLIOINK_FOLIOWAKE_QUERY").expect("set a query for a readable book");
    let title = std::env::var("FOLIOINK_FOLIOWAKE_TITLE").ok();
    let start = Instant::now();
    let mut transport = HostTransport { endpoint: None };
    let mut browse = |search: Search| {
        let catalog = fetch_search(
            &mut transport,
            &search,
            Limit::SILENCE,
            Arc::default(),
            None,
            true,
        )
        .unwrap();
        Browser::new(catalog)
    };
    let root = browse(Search::Feed(base));
    let matches = browse(root.search(0, &query).unwrap());
    let book = matches
        .destinations()
        .into_iter()
        .find(|d| {
            d.source.contains("/api/v1/books/")
                && !reader_request(d.source)
                && title
                    .as_ref()
                    .is_none_or(|t| d.label.lines().next() == Some(t.as_str()))
        })
        .expect("expected a matching book");
    let detail = browse(Search::Feed(book.source.into()));
    assert!(
        detail
            .publications()
            .all(|book| book.downloads().next().is_none())
    );
    let open = detail
        .destinations()
        .into_iter()
        .find(|d| reader_request(d.source) && d.source.ends_with("/open"))
        .expect("expected online reading");
    let page = fetch_reader(
        &mut transport,
        open.source,
        Limit::SILENCE,
        Arc::default(),
        None,
        true,
    )
    .unwrap();
    assert!(!page.text.trim().is_empty());
    eprintln!(
        "Guest search, details and reading in {:?}. First chapter contains {} bytes.",
        start.elapsed(),
        page.text.len()
    );
    if let Some(next) = page.next {
        let start = Instant::now();
        let second = fetch_reader(
            &mut transport,
            &next,
            Limit::SILENCE,
            Arc::default(),
            None,
            true,
        )
        .unwrap();
        assert!(second.prev.is_some());
        assert!(!second.text.trim().is_empty());
        eprintln!(
            "Second chapter in {:?} ({} bytes).",
            start.elapsed(),
            second.text.len()
        );
    }
}

#[test]
fn note_positions_are_utf8_bytes_in_joined_blocks_and_invalid_entries_are_ignored() {
    let (origin, server) = serve(vec![
        ("POST /api/v1/books/book-1/open", OPEN),
        (
            "GET /api/v1/reader/session-1/chapters/0?view=text-notes",
            r#"{"blocks":[{"text":" Ёж "},{"text":"Лес[1]"}],"notes":[{"start":1,"end":2,"text":"bad"},{"start":0,"end":9,"text":"bad"},{"start":11,"end":14,"text":"Верно."},{"start":11,"end":14,"text":"bad"},{"start":20,"end":23,"text":"bad"}]}"#,
        ),
        ("DELETE /api/v1/reader/session-1", CLOSED),
    ]);
    let page = read(&format!("{origin}{BOOK}/open")).unwrap();
    assert_eq!(page.notes.len(), 1);
    let note = &page.notes[0];
    assert_eq!(&page.text[note.start..note.end], "[1]");
    assert_eq!(note.text, "Верно.");
    server.join().unwrap();
}

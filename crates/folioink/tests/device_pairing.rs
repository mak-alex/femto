//! The opt-in test registers a real device. Use an isolated test server.
#![cfg(unix)]
#[path = "../src/host_http.rs"]
mod host_http;
#[path = "../../../firmware/picco/src/catalog_pairing.rs"]
mod pairing;

use folioink_catalog::{
    browser::Browser,
    deadline::Limit,
    foliowake::{fetch_search, normalize},
    http::{self, Transport, Url},
    search::Search,
};
use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, atomic::AtomicBool},
};

const HTTP: &str = "http://10.0.0.2:17410/";
const HTTPS: &str = "https://10.0.0.2:17411/";

struct Server(String);
struct Fixture(Cursor<String>);
impl Read for Fixture {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        self.0.read(dst)
    }
}
impl Write for Fixture {
    fn write(&mut self, src: &[u8]) -> io::Result<usize> {
        Ok(src.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Transport for Server {
    fn connect(
        &mut self,
        url: &Url,
        _: Limit,
        _: Arc<AtomicBool>,
    ) -> io::Result<Box<dyn http::Stream>> {
        assert_eq!(url.as_str(), format!("{HTTP}api/v1/folioink"));
        assert!(!self.0.is_empty());
        Ok(Box::new(Fixture(Cursor::new(std::mem::take(&mut self.0)))))
    }
}

#[test]
fn discovery_rejects_redirects_other_hosts_and_mismatched_ca() {
    let mut empty = Server(String::new());
    for url in [
        "http://shelf.example/",
        "http://203.0.113.5/",
        "http://127.0.0.1/",
        HTTPS,
        "http://10.0.0.2/?token=secret",
    ] {
        assert!(pairing::manifest(&mut empty, url, Limit::SILENCE, Arc::default()).is_err());
    }
    let mut redirect =
        Server("HTTP/1.1 302 Found\r\nLocation: http://other.example/\r\n\r\n".into());
    assert!(pairing::manifest(&mut redirect, HTTP, Limit::SILENCE, Arc::default()).is_err());
    let profile = pairing::test_profile(HTTP, HTTPS);
    for (port, fingerprint, valid) in [
        (17411, profile.sha256.as_str(), true),
        (0, &profile.sha256, false),
        (17411, &"0".repeat(64), false),
    ] {
        let reply = serde_json::json!({"port":port,"ca":profile.ca, "sha256":fingerprint});
        let mut server = Server(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{reply}"
        ));
        let result = pairing::manifest(&mut server, HTTP, Limit::SILENCE, Arc::default());
        assert_eq!(result.is_ok(), valid);
        if let Ok(manifest) = result {
            assert_eq!(manifest.address, HTTPS);
            assert_eq!(manifest.sha256, profile.sha256);
        }
    }
}

#[test]
fn stored_profile_is_pinned_to_one_private_origin() {
    let profile = pairing::test_profile(HTTP, HTTPS);
    let mut transport = profile.transport().unwrap();
    for address in [
        HTTP,
        "https://10.0.0.2:8888/api/v1/books",
        "https://10.0.0.3:17411/api/v1/books",
        "https://10.0.0.2:17411/opds",
    ] {
        assert!(
            matches!(transport.connect(&Url::parse(address).unwrap(),Limit::SILENCE, Arc::default()),Err(e) if e.kind()==io::ErrorKind::PermissionDenied)
        );
    }
    assert!(profile.auth().is_ok());
    for field in ["ca", "sha256", "token", "address", "source"] {
        let mut data = serde_json::to_value(&profile).unwrap();
        data[field] = "https://10.0.0.3:17411/".into();
        let altered: pairing::Profile = serde_json::from_value(data).unwrap();
        assert!(altered.auth().is_err());
        assert!(altered.transport().is_err());
    }
}

#[test]
#[ignore = "registers a new device profile on an isolated Foliowake instance"]
fn live_foliowake_pairing() {
    let source = normalize(&std::env::var("FOLIOINK_TEST_FOLIOWAKE_URL").unwrap()).unwrap();
    let expected = std::env::var("FOLIOINK_TEST_FOLIOWAKE_CA_SHA256").unwrap();
    let manifest = pairing::manifest(
        &mut host_http::HostTransport { endpoint: None },
        &source,
        Limit::SILENCE,
        Arc::default(),
    )
    .unwrap();
    assert!(manifest.sha256.eq_ignore_ascii_case(&expected));
    let profile = pairing::connect(
        &manifest,
        Limit::SILENCE,
        Arc::default(),
        folioink_catalog::http::Language::Kazakh,
    )
    .unwrap();
    let mut transport = profile.transport().unwrap();
    let auth = profile.auth().unwrap();
    let load = |t: &mut Box<dyn Transport>, search: Search| {
        Browser::new(
            fetch_search(
                t,
                &search,
                Limit::SILENCE,
                Arc::default(),
                Some(&auth),
                true,
            )
            .unwrap(),
        )
    };
    let home = load(&mut transport, Search::Feed(profile.address.clone()));
    let first = home
        .destinations()
        .into_iter()
        .find(|d| d.source.contains("/books/"))
        .expect("test library needs a supported book");
    let query = std::env::var("FOLIOINK_TEST_FOLIOWAKE_QUERY").unwrap_or_else(|_| {
        first
            .label
            .lines()
            .next()
            .unwrap()
            .rsplit(" · ")
            .next()
            .unwrap()
            .to_owned()
    });
    let results = load(&mut transport, home.search(0, &query).unwrap());
    let target = results
        .destinations()
        .into_iter()
        .find(|d| d.source.contains("/books/"))
        .expect("no supported results");
    let card = load(&mut transport, Search::Feed(target.source.to_owned()));
    let (format, url) = card
        .publications()
        .next()
        .unwrap()
        .downloads()
        .next()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut staged = folioink_reader::download::Staged::new(dir.path()).unwrap();
    let file = http::download_book(
        &mut transport,
        url,
        format,
        Limit::SILENCE,
        Arc::default(),
        Some(&auth),
        &mut staged,
    )
    .unwrap();
    let ready = staged.validate_as(format.extension(), || Ok(())).unwrap();
    let path = ready.publish(|from, to| std::fs::rename(from, to)).unwrap();
    assert_eq!(std::fs::metadata(path).unwrap().len(), file.bytes as u64);
    println!(
        "Paired, searched, downloaded and validated {} bytes ({})",
        file.bytes,
        format.label()
    );
}

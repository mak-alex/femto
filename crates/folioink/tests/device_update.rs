//! Run the Picco OTA policy and the shared HTTP client against scripted
//! GitHub responses. The ignored live test also checks the published assets.
#[cfg(unix)]
#[path = "../src/host_http.rs"]
mod host_http;
#[path = "../../../firmware/picco/src/update/release.rs"]
mod release;

use folioink_catalog::{deadline::Limit, http};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{self, Cursor, Read, Write},
    sync::{Arc, atomic::AtomicBool},
};

const CHECK: &str =
    "https://github.com/mak-alex/folioink/releases/latest/download/folioink-picco.json";
const MANIFEST: &str =
    "https://github.com/mak-alex/folioink/releases/download/v0.3.0/folioink-picco.json";
const IMAGE: &str =
    "https://github.com/mak-alex/folioink/releases/download/v0.3.0/folioink-picco.bin";
const CDN: &str = "https://release-assets.githubusercontent.com/github-production-release-asset/1514703273/abc?sp=r&sig=test";

struct Reply(Cursor<Vec<u8>>);
impl Read for Reply {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}
impl Write for Reply {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Server(VecDeque<(&'static str, String)>);
impl http::Transport for Server {
    fn connect(
        &mut self,
        url: &http::Url,
        _: Limit,
        _: Arc<AtomicBool>,
    ) -> io::Result<Box<dyn http::Stream>> {
        let (expected, response) = self.0.pop_front().expect("unexpected outgoing request");
        assert_eq!(url.as_str(), expected);
        Ok(Box::new(Reply(Cursor::new(response.into_bytes()))))
    }
}

fn redirect(to: &str) -> String {
    format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\n\r\n")
}

fn manifest() -> Value {
    json!({
        "version": "folioink-0.3.0", "chip": "esp32s3", "image": "folioink-picco.bin",
        "bytes": 5, "sha256": "ab".repeat(32), "display_levels": 4,
    })
}

fn reply(data: Value) -> String {
    let body = data.to_string();
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn folioink_manifest_and_resume_use_the_same_release_even_if_latest_changes() {
    let mut server = Server([
        (CHECK, redirect(MANIFEST)),
        (MANIFEST, redirect(CDN)),
        (CDN, reply(manifest())),
        (IMAGE, redirect(CDN)),
        (CDN, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 2-4/5\r\nContent-Length: 3\r\n\r\nage".into()),
    ].into());
    let checked = release::check(&mut server).unwrap();
    assert!(checked.newer_than("folioink-0.2.99"));
    assert!(!checked.newer_than("folioink-0.3.0"));
    assert!(!checked.newer_than("folioink-0.10.0"));
    assert!(!checked.newer_than("unknown"));
    let mut image = b"im".to_vec();
    checked.fetch_image(&mut server, 2, &mut image).unwrap();
    assert_eq!(image, b"image");
    assert!(server.0.is_empty());
}

#[test]
fn redirects_to_other_repositories_or_servers_never_reach_the_transport() {
    for other in [
        "https://github.com/eikopf/femto/releases/download/v0.3.0/folioink-picco.json",
        "https://github.com/mak-alex/other/releases/download/v0.3.0/folioink-picco.json",
        "https://github.com/mak-alex/folioink-other/releases/download/v0.3.0/folioink-picco.json",
        "https://github.com/mak-alex/folioink/releases-other/download/v0.3.0/folioink-picco.json",
        "https://github.com.invalid/mak-alex/folioink/releases/download/v0.3.0/folioink-picco.json",
        "https://release-assets.githubusercontent.com/github-production-release-asset/15147032730/abc",
        "http://github.com/mak-alex/folioink/releases/download/v0.3.0/folioink-picco.json",
    ] {
        let mut check = Server([(CHECK, redirect(other))].into());
        assert!(release::check(&mut check).is_err());
        let mut image = Server([(CHECK, reply(manifest())), (IMAGE, redirect(other))].into());
        let checked = release::check(&mut image).unwrap();
        assert!(checked.fetch_image(&mut image, 0, &mut Vec::new()).is_err());
    }
}

#[test]
fn invalid_metadata_is_rejected_before_the_download_is_offered() {
    for (key, invalid) in [
        ("version", json!("folioink-0.3.0-rc1")),
        ("version", json!("folioink-+0.2.0")),
        ("version", json!("folioink-0.3.0/other")),
        ("version", json!("folioink-1.0")),
        ("chip", json!("esp32")),
        ("image", json!("other.bin")),
        ("sha256", json!("gg".repeat(32))),
        ("sha256", json!("0000")),
        ("bytes", json!(0)),
        ("bytes", json!(0xE70001)),
    ] {
        let mut data = manifest();
        data[key] = invalid;
        assert!(release::check(&mut Server([(CHECK, reply(data))].into())).is_err());
    }
}

#[cfg(unix)]
#[test]
#[ignore = "downloads the current public Picco release from GitHub over HTTPS"]
fn live_picco_release() {
    let mut transport = host_http::HostTransport { endpoint: None };
    let checked = release::check(&mut transport).expect("fetch the published OTA manifest");
    let mut image = Vec::new();
    checked
        .fetch_image(&mut transport, 0, &mut image)
        .expect("fetch the image at the checked tag");
    assert_eq!(image.len() as u64, checked.bytes);
    let hash = folioink_reader::hashing::digest(image.as_slice()).unwrap();
    let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    assert!(hex.eq_ignore_ascii_case(&checked.sha256));

    // ESP image header, chip ID and application descriptor of a Picco.
    assert!(image.len() > 4096);
    assert_eq!(image[0], 0xe9);
    assert_eq!(&image[12..14], &9u16.to_le_bytes());
    assert_eq!(&image[32..36], &0xabcd5432u32.to_le_bytes());
    let version = image[48..80].split(|&b| b == 0).next().unwrap();
    assert_eq!(version, checked.version.as_bytes());

    let offset = image.len() - 4096;
    let mut tail = Vec::new();
    checked
        .fetch_image(&mut transport, offset as u64, &mut tail)
        .expect("resume the last 4 KiB using an HTTP range");
    assert_eq!(tail.as_slice(), &image[offset..]);
    println!(
        "{} · {} bytes · SHA-256 {hex}",
        checked.version, checked.bytes
    );
}

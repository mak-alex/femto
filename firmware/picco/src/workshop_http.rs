//! Only served from an explicitly opened, single-client workshop hotspot.
//! Assets live in flash. Only the game API can access a card, never by URL.
use folioink_rpg::workshop::web;
use std::{
    io::{self, Read, Write},
    net::TcpStream,
    path::Path,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::{Duration, Instant},
};

pub struct Workshop {
    prefix: String,
    language: &'static str,
}

enum Route<'a> {
    Redirect,
    Asset(&'static str, &'static [u8]),
    Rpc(&'a str, usize),
}

macro_rules! asset {
    ($mime:literal, $path:literal) => {
        Route::Asset(
            $mime,
            include_bytes!(concat!("../../../tools/world-builder/", $path)),
        )
    };
}

impl Workshop {
    pub fn new(random: [u8; 16], language: &'static str) -> Self {
        Self {
            prefix: format!("/{:032x}/", u128::from_le_bytes(random)),
            language,
        }
    }

    fn route<'a>(&self, header: &'a [u8], host: &str) -> Option<Route<'a>> {
        let mut lines = std::str::from_utf8(header).ok()?.split("\r\n");
        let (method, path) = lines.next()?.strip_suffix(" HTTP/1.1")?.split_once(' ')?;
        let (mut authority, mut origin, mut marker, mut len) = (None, None, None, None);
        for line in lines {
            let (key, value) = line.split_once(':')?;
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            {
                return None;
            }
            let slot = match key.to_ascii_lowercase().as_str() {
                "host" => &mut authority,
                "origin" => &mut origin,
                "x-folioink-workshop" => &mut marker,
                "content-length" => &mut len,
                "transfer-encoding" | "expect" | "content-encoding" => return None,
                "sec-fetch-site" if !matches!(value.trim(), "same-origin" | "none") => return None,
                _ => continue,
            };
            if slot.replace(value.trim()).is_some() {
                return None;
            }
        }
        if authority? != host || origin.is_some_and(|v| v.strip_prefix("http://") != Some(host)) {
            return None;
        }
        if method == "GET" && len.is_none_or(|n| n == "0") {
            if path == "/" {
                return Some(Route::Redirect);
            }
            return Some(match path.strip_prefix(&self.prefix)? {
                "" => asset!("text/html; charset=utf-8", "index.html"),
                "style.css" => asset!("text/css; charset=utf-8", "style.css"),
                "app.js" => asset!("text/javascript; charset=utf-8", "app.js"),
                "forms.js" => asset!("text/javascript; charset=utf-8", "forms.js"),
                "device.js" => asset!("text/javascript; charset=utf-8", "device.js"),
                _ => return None,
            });
        }
        if method != "POST" || origin.is_none() || marker != Some("1") {
            return None;
        }
        let op = path.strip_prefix(&self.prefix)?;
        let size = len?.parse().ok()?;
        let limit = match op {
            "publish" | "check" => web::MAX_BODY,
            "list" | "language" | "new" | "open" | "art" => 4096,
            _ => return None,
        };
        (1..=limit).contains(&size).then_some(Route::Rpc(op, size))
    }

    /// Ok(true) counts as activity. Unknown URLs never extend the session.
    pub fn serve(
        &self,
        stream: TcpStream,
        host: &str,
        root: &Path,
        stop: &AtomicBool,
    ) -> io::Result<bool> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_millis(900)))?;
        stream.set_write_timeout(Some(Duration::from_millis(900)))?;
        self.exchange(stream, host, root, stop)
    }

    fn exchange(
        &self,
        mut stream: impl Read + Write,
        host: &str,
        root: &Path,
        stop: &AtomicBool,
    ) -> io::Result<bool> {
        let start = Instant::now();
        let running = || !stop.load(Relaxed) && start.elapsed() < Duration::from_secs(60);
        let mut header = [0u8; 4096];
        let mut used = 0;
        while running() && start.elapsed() < Duration::from_secs(5) && used < header.len() {
            let n = stream.read(&mut header[used..])?;
            if n == 0 {
                return Ok(false);
            }
            let from = used.saturating_sub(3);
            used += n;
            let Some(end) = header[from..used]
                .windows(4)
                .position(|p| p == b"\r\n\r\n")
                .map(|i| i + from)
            else {
                continue;
            };
            let reply;
            let json = "application/json; charset=utf-8";
            let (status, mime, body): (&str, &str, &[u8]) = match self.route(&header[..end], host) {
                None => ("400 Bad Request", json, b"{}"),
                Some(Route::Redirect) => {
                    write!(
                        stream,
                        "HTTP/1.1 303 See Other\r\nLocation: {}\r\nConnection: close\r\nContent-Length: 0\r\nCache-Control: no-store\r\n\r\n",
                        self.prefix
                    )?;
                    return Ok(false);
                }
                Some(Route::Asset(mime, bytes)) => ("200 OK", mime, bytes),
                Some(Route::Rpc(op, len)) => {
                    let mut payload = Vec::new();
                    payload.try_reserve_exact(len).map_err(io::Error::other)?;
                    let mut input = header[end + 4..used].chain(&mut stream);
                    while payload.len() < len && running() {
                        let mut part = [0u8; 2048];
                        let size = part.len().min(len - payload.len());
                        let got = input.read(&mut part[..size])?;
                        if got == 0 {
                            return Ok(false);
                        }
                        payload.extend_from_slice(&part[..got]);
                    }
                    if !running() {
                        return Ok(false);
                    }
                    if op == "language" {
                        let value = if self.language == "kk" {
                            br#"{"language":"kk","device":true}"#
                        } else if self.language == "en" {
                            br#"{"language":"en","device":true}"#
                        } else {
                            br#"{"language":"ru","device":true}"#
                        };
                        ("200 OK", json, value)
                    } else {
                        match web::handle(root, op, &payload) {
                            Ok(bytes) => {
                                reply = bytes;
                                (
                                    "200 OK",
                                    if op == "art" {
                                        "application/octet-stream"
                                    } else {
                                        json
                                    },
                                    &reply,
                                )
                            }
                            Err(error) => {
                                reply = serde_json::to_vec(
                                    &serde_json::json!({"error":error.to_string()}),
                                )?;
                                ("422 Unprocessable Content", json, &reply)
                            }
                        }
                    }
                }
            };
            if !running() {
                return Ok(false);
            }
            write!(
                stream,
                "HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )?;
            let mut rest = body;
            while !rest.is_empty() && running() {
                let n = stream.write(&rest[..rest.len().min(4096)])?;
                if n == 0 {
                    return Ok(false);
                }
                rest = &rest[n..];
            }
            return Ok(rest.is_empty() && status.starts_with("200"));
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SlowClient<'a> {
        request: &'a [u8],
        response: Vec<u8>,
        cancel_at: usize,
        stop: &'a AtomicBool,
    }

    impl Read for SlowClient<'_> {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            let n = dst.len().min(3);
            let count = self.request.read(&mut dst[..n])?;
            if self.request.len() <= self.cancel_at && self.cancel_at != 0 {
                self.stop.store(true, Relaxed);
            }
            Ok(count)
        }
    }

    impl Write for SlowClient<'_> {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.response.write(&data[..data.len().min(31)])
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn partial_requests_use_the_ui_locale_and_can_be_stopped_mid_upload() {
        let host = "192.168.4.1";
        for language in ["kk", "en"] {
            let editor = Workshop::new([4; 16], language);
            let temp = tempfile::tempdir().unwrap();
            for (op, cancel_at) in [("language", 0), ("publish", 7)] {
                let body = r#"{"language":"ru"}"#;
                let request = format!(
                    "POST {}{op} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Length: {}\r\nX-FolioInk-Workshop: 1\r\n\r\n{body}",
                    editor.prefix,
                    body.len()
                );
                let stop = AtomicBool::new(false);
                let mut client = SlowClient {
                    request: request.as_bytes(),
                    response: vec![],
                    cancel_at,
                    stop: &stop,
                };
                let sent = editor
                    .exchange(&mut client, host, temp.path(), &stop)
                    .unwrap();
                assert_eq!(sent, cancel_at == 0);
                if sent {
                    assert!(client.response.ends_with(
                        format!(r#"{{"language":"{language}","device":true}}"#).as_bytes()
                    ));
                } else {
                    assert!(client.response.is_empty() && !client.request.is_empty());
                    assert!(temp.path().read_dir().unwrap().next().is_none());
                }
            }
        }
    }

    #[test]
    fn card_files_books_and_cross_origin_requests_are_never_routed() {
        let editor = Workshop::new([85; 16], "ru");
        let host = "192.168.4.1";
        let url = &editor.prefix;
        let valid = format!(
            "POST {url}list HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Length: 2\r\nX-FolioInk-Workshop: 1"
        );
        assert!(matches!(
            editor.route(valid.as_bytes(), host),
            Some(Route::Rpc("list", 2))
        ));
        for bad in [
            valid.replace("POST", "PUT"),
            valid.replace("list", "book"),
            valid.replace("list", "../secret"),
            valid.replace("http://192.168.4.1", "http://invalid"),
            valid.replace("X-FolioInk-Workshop", "No-Marker"),
            valid.replace("Length: 2", "Length: 9999999"),
            valid.replace(url, "/"),
            format!("{valid}\r\nContent-Length: 0"),
            format!("{valid}\r\nTransfer-Encoding: chunked"),
            format!("GET {url}../folioink/private HTTP/1.1\r\nHost: {host}"),
        ] {
            assert!(editor.route(bad.as_bytes(), host).is_none(), "{bad}");
        }
    }
}

//! Single-client hotspot. Every session is either a book receiver or a
//! workshop. The mode cannot change without recreating the access point.
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const LIBRARY: &str = "/sdcard/folioink";
const WINDOW: Duration = Duration::from_secs(600);
const MAX_BOOK: usize = 128 * 1024 * 1024;
const PAGE: &str = include_str!("transfer.html");

pub type Editor = Box<dyn Fn(TcpStream, &str, &Path, &AtomicBool) -> io::Result<bool> + Send>;

#[derive(Default)]
struct Progress {
    language: &'static str,
    stop: AtomicBool,
    books: AtomicUsize,
}

pub struct Session {
    progress: Arc<Progress>,
    worker: Option<JoinHandle<()>>,
    pub address: Ipv4Addr,
    pub ssid: String,
    pub password: String,
}

impl Session {
    pub fn start(
        address: Ipv4Addr,
        ssid: String,
        password: String,
        language: &'static str,
        editor: Option<Editor>,
    ) -> io::Result<Self> {
        if !address.is_private() {
            return Err(io::Error::other("Wi-Fi AP address unavailable"));
        }
        let listener = TcpListener::bind((address, 80))?;
        listener.set_nonblocking(true)?;
        let progress = Arc::new(Progress {
            language,
            ..Progress::default()
        });
        let state = progress.clone();
        let worker = thread::Builder::new()
            .name(
                if editor.is_some() {
                    "workshop"
                } else {
                    "books"
                }
                .into(),
            )
            .stack_size(if editor.is_some() {
                96 * 1024
            } else {
                48 * 1024
            })
            .spawn(move || {
                let mut until = Instant::now() + WINDOW;
                let host = address.to_string();
                while !state.stop.load(Relaxed) && Instant::now() < until {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if let Some(editor) = &editor {
                                if editor(stream, &host, Path::new(LIBRARY), &state.stop)
                                    .unwrap_or(false)
                                {
                                    until = Instant::now() + WINDOW;
                                }
                            } else {
                                let _ = serve(stream, &host, &state, until);
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(50));
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            progress,
            worker: Some(worker),
            address,
            ssid,
            password,
        })
    }

    pub fn received(&self) -> usize {
        self.progress.books.load(Relaxed)
    }

    pub fn finished(&self) -> bool {
        self.worker.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn close(&mut self) {
        self.progress.stop.store(true, Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

// The page sends a raw File, not a multipart envelope. The custom name
// header forces cross-origin scripts to preflight. We don't serve OPTIONS.
#[derive(Debug, PartialEq)]
enum Request {
    Page,
    Book(String, usize),
}

fn request(header: &[u8], host: &str) -> Option<Request> {
    let mut lines = std::str::from_utf8(header).ok()?.split("\r\n");
    let put = match lines.next()? {
        "GET / HTTP/1.1" => false,
        "PUT /book HTTP/1.1" => true,
        _ => return None,
    };
    let (mut authority, mut name, mut size) = (None, None, None);
    for line in lines {
        let (field, value) = line.split_once(':')?;
        let value = value.trim();
        let slot = if field.eq_ignore_ascii_case("Host") {
            &mut authority
        } else if field.eq_ignore_ascii_case("X-Book-Name") {
            &mut name
        } else if field.eq_ignore_ascii_case("Content-Length") {
            &mut size
        } else if field.eq_ignore_ascii_case("Transfer-Encoding")
            || field.eq_ignore_ascii_case("Content-Encoding")
            || field.eq_ignore_ascii_case("Expect")
            || (field.eq_ignore_ascii_case("Origin") && value.strip_prefix("http://") != Some(host))
        {
            return None;
        } else {
            continue;
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    if authority? != host {
        return None;
    }
    if !put {
        return Some(Request::Page);
    }
    let len = size?.parse().ok()?;
    (1..=MAX_BOOK)
        .contains(&len)
        .then_some(Request::Book(filename(name?)?, len))
}

fn filename(encoded: &str) -> Option<String> {
    let mut text = Vec::new();
    let mut bytes = encoded.bytes();
    while let Some(byte) = bytes.next() {
        text.push(if byte == b'%' {
            let digit = |b: u8| (b as char).to_digit(16);
            (digit(bytes.next()?)? * 16 + digit(bytes.next()?)?) as u8
        } else {
            byte
        });
    }
    let name = String::from_utf8(text).ok()?;
    let lower = name.to_ascii_lowercase();
    if name.len() > 220
        || name.trim() != name
        || name.starts_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        || ![".fb2", ".fb2.zip", ".fbz", ".epub", ".opub", ".txt"]
            .iter()
            .any(|ext| lower.ends_with(ext))
    {
        return None;
    }
    Some(name)
}

fn receive(
    root: &Path,
    name: &str,
    len: usize,
    input: &mut impl Read,
    running: impl Fn() -> bool,
) -> io::Result<()> {
    let target = root.join(name);
    if target.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let temp = root.join(format!(".{name}.upload"));
    let mut file = File::options().write(true).create_new(true).open(&temp)?;
    let result = (|| {
        let mut remaining = len;
        let mut buffer = vec![0u8; 8192];
        while remaining > 0 {
            if !running() {
                return Err(io::ErrorKind::ConnectionAborted.into());
            }
            let count = buffer.len().min(remaining);
            let mut filled = 0;
            while filled < count {
                if !running() {
                    return Err(io::ErrorKind::ConnectionAborted.into());
                }
                let n = input.read(&mut buffer[filled..count])?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                filled += n;
            }
            file.write_all(&buffer[..count])?;
            remaining -= count;
        }
        file.sync_all()?;
        drop(file); // FatFs rejects a rename of an open file.
        if !running() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        // Unlike POSIX rename, FatFs rename fails on an existing target.
        #[cfg(target_os = "espidf")]
        fs::rename(&temp, &target)?;
        #[cfg(not(target_os = "espidf"))]
        fs::hard_link(&temp, &target)?;
        Ok(())
    })();
    if result.is_err() || !cfg!(target_os = "espidf") {
        let _ = fs::remove_file(temp);
    }
    result
}

fn serve(mut stream: TcpStream, host: &str, progress: &Progress, until: Instant) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_millis(900)))?;
    stream.set_write_timeout(Some(Duration::from_millis(900)))?;
    respond(&mut stream, Path::new(LIBRARY), host, progress, until)
}

fn respond(
    stream: &mut (impl Read + Write),
    root: &Path,
    host: &str,
    progress: &Progress,
    until: Instant,
) -> io::Result<()> {
    let running = || !progress.stop.load(Relaxed) && Instant::now() < until;
    let mut buffer = [0u8; 4096];
    let mut used = 0;
    let headers_until = Instant::now() + Duration::from_secs(5);
    let request = loop {
        if used == buffer.len() || !running() || Instant::now() >= headers_until {
            break None;
        }
        let n = stream.read(&mut buffer[used..])?;
        if n == 0 {
            return Ok(());
        }
        let search = used.saturating_sub(3);
        used += n;
        if let Some(start) = buffer[search..used]
            .windows(4)
            .position(|p| p == b"\r\n\r\n")
        {
            let end = search + start;
            break request(&buffer[..end], host).map(|r| (r, end + 4));
        }
    };
    let (status, body) = match request {
        Some((Request::Page, _)) => ("200 OK", PAGE),
        Some((Request::Book(name, len), offset)) => {
            let mut input = buffer[offset..used].chain(&mut *stream);
            match receive(root, &name, len, &mut input, running) {
                Ok(()) => {
                    progress.books.fetch_add(1, Relaxed);
                    ("201 Created", "")
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => ("409 Conflict", ""),
                Err(_) => ("500 Upload failed", ""),
            }
        }
        None => ("400 Bad Request", ""),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )?;
    // All tags occupy the same number of bytes. Leave the page in flash.
    if matches!(progress.language, "en" | "kk")
        && let Some((start, end)) = body.split_once("lang=\"ru\"")
    {
        stream.write_all(start.as_bytes())?;
        write!(stream, "lang=\"{}\"", progress.language)?;
        return stream.write_all(end.as_bytes());
    }
    stream.write_all(body.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const HOST: &str = "192.168.4.1";

    struct Browser {
        input: Cursor<Vec<u8>>,
        out: Vec<u8>,
        step: usize,
    }

    impl Read for Browser {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let take = buffer.len().min(self.step);
            self.input.read(&mut buffer[..take])
        }
    }

    impl Write for Browser {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.out.write(buffer)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn localized_transfer_page_has_the_same_declared_length() {
        for language in ["en", "ru", "kk"] {
            let mut browser = Browser {
                input: Cursor::new(format!("GET / HTTP/1.1\r\nHost: {HOST}\r\n\r\n").into_bytes()),
                out: Vec::new(),
                step: 17,
            };
            let progress = Progress {
                language,
                ..Progress::default()
            };
            respond(
                &mut browser,
                Path::new("."),
                HOST,
                &progress,
                Instant::now() + WINDOW,
            )
            .unwrap();
            let out = std::str::from_utf8(&browser.out).unwrap();
            let (header, html) = out.split_once("\r\n\r\n").unwrap();
            assert!(html.contains(&format!("<html lang=\"{language}\">")));
            assert!(header.contains(&format!("Content-Length: {}", html.len())));
        }
    }

    fn exchange(root: &Path, request: Vec<u8>, step: usize, expected: u16) {
        let mut browser = Browser {
            input: Cursor::new(request),
            out: Vec::new(),
            step,
        };
        let progress = Progress::default();
        respond(&mut browser, root, HOST, &progress, Instant::now() + WINDOW).unwrap();
        assert!(
            browser
                .out
                .starts_with(format!("HTTP/1.1 {expected} ").as_bytes())
        );
        assert_eq!(progress.books.load(Relaxed), usize::from(expected == 201));
        if expected == 200 {
            assert!(browser.out.ends_with(PAGE.as_bytes()));
        }
    }

    fn upload(name: &str, len: usize, bytes: &[u8]) -> Vec<u8> {
        let mut data = format!(
            "PUT /book HTTP/1.1\r\nHost: {HOST}\r\nOrigin: http://{HOST}\r\nX-Book-Name: {name}\r\nContent-Length: {len}\r\n\r\n"
        ).into_bytes();
        data.extend_from_slice(bytes);
        data
    }

    #[test]
    fn fragmented_requests_publish_once_and_preserve_existing_files() {
        let root = std::env::temp_dir().join(format!("transfer-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        exchange(
            &root,
            format!("GET / HTTP/1.1\r\nHost: {HOST}\r\n\r\n").into_bytes(),
            1,
            200,
        );
        let data = vec![0xba; 8192 * 3 + 9];
        let name = "%D0%AF%20%D0%B8%20%D1%82%D1%8B.FB2.ZIP";
        exchange(&root, upload(name, data.len(), &data), 3, 201);
        exchange(&root, upload(name, 2, b"no"), 4096, 409);
        assert_eq!(fs::read(root.join("Я и ты.FB2.ZIP")).unwrap(), data);
        exchange(&root, upload("one.txt", 3, b"abc"), 4096, 201);
        assert_eq!(fs::read(root.join("one.txt")).unwrap(), b"abc");
        exchange(&root, upload("short.opub", 8, b"123"), 100, 500);
        let mut input = &b"broken"[..];
        assert!(receive(&root, "stop.epub", 6, &mut input, || false).is_err());
        fs::write(root.join(".other.fb2.upload"), b"keep").unwrap();
        exchange(&root, upload("other.fb2", 2, b"xx"), 1, 409);
        assert_eq!(fs::read(root.join(".other.fb2.upload")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_names_are_restricted_to_single_utf8_book_components() {
        for invalid in [
            "../x.opub",
            "%2fetc%2fpasswd.txt",
            "a%5cb.epub",
            ".hidden.epub",
            "test%00.txt",
            "C:%5Cx.fb2",
            "%FF.txt",
            "abc.epub ",
            ".epub",
            "x.pdb",
            "x.zip",
            "x%0D%0A.fb2",
            "x.json",
            "x.bin",
            "x.f%zzb2",
        ] {
            assert_eq!(filename(invalid), None, "{invalid}");
        }
        assert!(filename(&format!("{}.txt", "a".repeat(221))).is_none());
        for ext in ["opub", "txt", "fbz", "epub", "FB2", "fb2.zip"] {
            assert!(filename(&format!("Book.{ext}")).is_some());
        }
    }

    #[test]
    fn restrict_host_origin_and_request_framing() {
        let headers = format!(
            "PUT /book HTTP/1.1\r\nHost: {HOST}\r\nX-Book-Name: a.txt\r\nContent-Length: 3"
        );
        assert_eq!(
            request(headers.as_bytes(), HOST),
            Some(Request::Book("a.txt".into(), 3))
        );
        for invalid in [
            "Content-Length: 3",
            "Origin: https://example.org",
            "Transfer-Encoding: chunked",
            "X-Book-Name: b.txt",
            "Host: evil.local",
        ] {
            assert!(request(format!("{headers}\r\n{invalid}").as_bytes(), HOST).is_none());
        }
        assert!(request(headers.as_bytes(), "evil.local").is_none());
        for size in [0, MAX_BOOK + 1, usize::MAX] {
            let request = upload("a.txt", size, &[]);
            exchange(Path::new("."), request, 5, 400);
        }
    }
}

//! Local harness for the exact hotspot handler. No device or user profile.
#[path = "../../../firmware/picco/src/workshop_http.rs"]
mod workshop_http;

use std::{
    fs::File,
    io::{self, Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    // The optimised harness can also exercise the reader's stack budget.
    if cfg!(debug_assertions) {
        return run();
    }
    std::thread::Builder::new()
        .stack_size(96 * 1024)
        .spawn(run)?
        .join()
        .unwrap()
}

fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(
        args.next()
            .expect("web-workshop <temporary library directory> [en|ru|kk]"),
    );
    assert!(
        root.is_dir() && !root.is_symlink(),
        "Expected a temporary library directory"
    );
    let language = match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("kk") => "kk",
        Some("en") => "en",
        _ => "ru",
    };
    let mut random = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    let editor = workshop_http::Workshop::new(random, language);
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let host = listener.local_addr()?.to_string();
    println!("http://{host}/");
    io::stdout().flush()?;
    let mut active = Instant::now();
    while active.elapsed() < Duration::from_secs(600) {
        match listener.accept() {
            Ok((stream, _)) => {
                if editor
                    .serve(stream, &host, &root, &AtomicBool::new(false))
                    .unwrap_or(false)
                {
                    active = Instant::now();
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25))
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

use esp_idf_svc::sys;
use folioink_picco_board::console::{CHUNK_BYTES, Command, Parser, crc32};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

/// File commands are confined to the device data directory.
const ROOT: &str = "/sdcard/folioink";
const CHUNK_TIMEOUT_MS: u32 = 5000;
/// How often an unanswered acknowledgement is repeated.
const ACK_REPEAT_MS: u32 = 1000;

/// Takes the device off the USB bus, or puts it back. A device that sleeps
/// while attached stops answering a host that still sees it there, and a host
/// has stopped asking, or lost its whole controller, over that; off the bus
/// there is nothing for it to ask. Attaching makes the host enumerate again.
pub fn set_attached(attached: bool) {
    // USB_SERIAL_JTAG_CONF0_REG: PAD_PULL_OVERRIDE puts the pull resistors
    // under the bits beside it, and clearing DP_PULLUP reads as unplugged.
    const CONF0: *mut u32 = 0x6003_8018 as *mut u32;
    const PAD_PULL_OVERRIDE: u32 = 1 << 8;
    const DP_PULLUP: u32 = 1 << 9;
    unsafe {
        let conf = CONF0.read_volatile();
        CONF0.write_volatile(if attached {
            (conf & !PAD_PULL_OVERRIDE) | DP_PULLUP
        } else {
            (conf | PAD_PULL_OVERRIDE) & !DP_PULLUP
        });
    }
}

pub struct Console {
    parser: Parser,
    enabled: bool,
}

impl Console {
    pub fn open() -> Self {
        let driver_ready = unsafe {
            if sys::usb_serial_jtag_is_driver_installed() {
                true
            } else if sys::esp_reset_reason() == sys::esp_reset_reason_t_ESP_RST_INT_WDT {
                // A diagnostic driver must not keep the reader in a reset loop.
                // Leave the polling log available until the next normal boot.
                false
            } else {
                // ESP32-S3 USB_SERIAL_JTAG_INT_ENA_REG. The ROM can leave
                // BUS_RESET enabled (observed 0x204). IDF 5.5.2 ORs in RX
                // before attaching an ISR that only handles RX and TX. Mask
                // inherited sources first. Keep raw FIFO status intact.
                const INT_ENA: *mut u32 = 0x6003_8010 as *mut u32;
                INT_ENA.write_volatile(0);
                let mut config = sys::usb_serial_jtag_driver_config_t {
                    tx_buffer_size: 2048,
                    // Holds one upload chunk between acknowledgements.
                    rx_buffer_size: 2 * CHUNK_BYTES as u32,
                };
                sys::usb_serial_jtag_driver_install(&mut config) == sys::ESP_OK
            }
        };
        // ESP-IDF 5.5.2 nonblocking VFS reads inspect the driver's RX ring.
        // The default polling console has no ring and always reports no data.
        if driver_ready {
            unsafe { sys::esp_vfs_usb_serial_jtag_use_driver() };
        }
        let enabled = unsafe {
            let flags = sys::fcntl(0, sys::F_GETFL as _);
            driver_ready
                && flags >= 0
                && sys::fcntl(0, sys::F_SETFL as _, flags | sys::O_NONBLOCK as i32) == 0
        };
        log::info!("USB console enabled={enabled}");
        Self {
            parser: Parser::default(),
            enabled,
        }
    }

    pub fn timing(&self, message: std::fmt::Arguments<'_>) {
        if self.enabled && unsafe { sys::usb_serial_jtag_is_connected() } {
            let ms = unsafe { sys::esp_timer_get_time() } / 1000;
            let line = format!("I ({ms}) folioink_picco: {message}\r\n");
            // The reader never waits for a host to drain timing reports.
            unsafe { sys::usb_serial_jtag_write_bytes(line.as_ptr().cast(), line.len(), 0) };
        }
    }

    /// Queue the complete reply together. In IDF 5.5.2 the VFS writes one
    /// byte at a time, silently dropping a tail on a full ring. O_NONBLOCK
    /// only affects input. The driver enqueues a whole buffer or none of it.
    pub fn status(
        &self,
        page: usize,
        pages: usize,
        menu: bool,
        (books, hits, elapsed, scanning): (usize, usize, Duration, bool),
        progress: Option<(u32, u64, Duration)>,
    ) {
        use std::fmt::Write as _;
        let mut reply = String::with_capacity(512);
        if let Some((bytes, total, time)) = progress {
            let _ = write!(
                reply,
                "FB2 background: {bytes}/{total} bytes in {} ms\r\n",
                time.as_millis()
            );
        }
        crate::heap_lines("usb status", |line| {
            let _ = write!(reply, "{line}\r\n");
        });
        let _ = write!(
            reply,
            "USB library: books={books} hits={hits} ms={} scanning={scanning}\r\n\
             USB status: page={page} pages={pages} menu={menu}\r\n",
            elapsed.as_millis()
        );
        // Only a live request can get here. Allow a few USB frames for
        // a previous packet to drain; the host can retry this query.
        unsafe { sys::usb_serial_jtag_write_bytes(reply.as_ptr().cast(), reply.len(), 4) };
    }

    pub fn poll(&mut self) -> Option<Command> {
        if !self.enabled {
            return None;
        }
        // Bound work per reader tick and retain unread commands in the USB FIFO.
        for _ in 0..32 {
            let mut byte = 0u8;
            let count = unsafe { sys::read(0, (&mut byte as *mut u8).cast(), 1) };
            if count != 1 {
                return None;
            }
            if let Some(command) = self.parser.push(byte) {
                return Some(command);
            }
        }
        None
    }

    /// The storage handoff resets the serial controller. Let this one reply
    /// drain before restarting, with a bounded wait if the host disappears.
    pub fn storage_reply(&self, error: Option<&str>) {
        let reply = match error {
            Some(reason) => format!("USB storage: error {reason}\r\n"),
            None => "USB storage: ready\r\n".to_string(),
        };
        unsafe {
            sys::usb_serial_jtag_write_bytes(reply.as_ptr().cast(), reply.len(), 10);
            sys::usb_serial_jtag_wait_tx_done(20);
        }
    }

    /// Runs a file command to completion and reports the outcome on the console.
    pub fn files(&mut self, command: &Command) {
        let result = match command {
            Command::Put { len, crc, path } => put(*len, *crc, &target(path)),
            Command::List(path) => list(&target(path)),
            Command::Show(path) => show(&target(path)),
            Command::Remove(path) => fs::remove_file(target(path)).map_err(|e| e.to_string()),
            _ => return,
        };
        match result {
            Ok(()) => log::info!("USB file: done"),
            Err(error) => log::warn!("USB file: error {error}"),
        }
    }
}

fn target(path: &str) -> PathBuf {
    Path::new(ROOT).join(path)
}

fn list(directory: &Path) -> Result<(), String> {
    for entry in fs::read_dir(directory)
        .map_err(|e| e.to_string())?
        .take(256)
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        log::info!(
            "USB ls: {} {} {}",
            if metadata.is_dir() { 'd' } else { 'f' },
            metadata.len(),
            entry.file_name().to_string_lossy()
        );
    }
    Ok(())
}

/// Prints the last lines of a text file: the records on the card grow at
/// the end, and the newest are the ones asked about. Lines are cut to what a
/// log line carries.
fn show(file: &Path) -> Result<(), String> {
    use std::io::{BufRead, Seek, SeekFrom};
    const SHOWN: u64 = 16 * 1024;
    let mut file = fs::File::open(file).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let skipped = len.saturating_sub(SHOWN);
    file.seek(SeekFrom::Start(skipped))
        .map_err(|e| e.to_string())?;
    // A start inside the file is most likely inside a line.
    let whole = usize::from(skipped > 0);
    for line in std::io::BufReader::new(file).split(b'\n').skip(whole) {
        let line = line.map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&line[..line.len().min(200)]);
        log::info!("USB cat: {}", text.trim_end());
    }
    Ok(())
}

/// Stop-and-wait transfer: the driver drops bytes when its ring overflows,
/// so the host sends one chunk per acknowledgement. Log lines from other
/// threads can break an acknowledgement apart on the wire, so it is
/// repeated while the chunk it asks for has not begun to arrive. A broken
/// one can only name an earlier offset, which the host ignores.
fn put(len: u32, crc: u32, path: &Path) -> Result<(), String> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    let received = (|| {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = fs::File::create(&partial).map_err(|e| e.to_string())?;
        let mut chunk = [0u8; CHUNK_BYTES];
        let (mut total, mut sum) = (0u32, 0u32);
        while total < len {
            let wanted = ((len - total) as usize).min(CHUNK_BYTES);
            let mut filled = 0;
            let started = std::time::Instant::now();
            let mut asked = None;
            while filled < wanted {
                let waited = started.elapsed().as_millis() as u32;
                if waited > CHUNK_TIMEOUT_MS {
                    return Err(format!("timeout after {} bytes", total as usize + filled));
                }
                if filled == 0 && asked != Some(waited / ACK_REPEAT_MS) {
                    asked = Some(waited / ACK_REPEAT_MS);
                    log::info!("USB put: ack {total}");
                }
                filled += unsafe {
                    sys::usb_serial_jtag_read_bytes(
                        chunk[filled..].as_mut_ptr().cast(),
                        (wanted - filled) as u32,
                        10,
                    )
                } as usize;
            }
            file.write_all(&chunk[..wanted])
                .map_err(|e| e.to_string())?;
            sum = crc32(sum, &chunk[..wanted]);
            total += wanted as u32;
        }
        if sum != crc {
            return Err(format!("checksum {sum:08x} does not match"));
        }
        file.sync_all().map_err(|e| e.to_string())
    })();
    let published = received.and_then(|()| {
        // FAT rename does not replace an existing file.
        let _ = fs::remove_file(path);
        fs::rename(&partial, path).map_err(|e| e.to_string())
    });
    if published.is_err() {
        let _ = fs::remove_file(&partial);
    }
    published
}

/// A fixed read-only query. File commands remain confined to ROOT.
pub fn dump_card() {
    let report = folioink_reader::state::card::inventory(Path::new("/sdcard"));
    let mut out = std::io::stdout().lock();
    let Ok(bytes) = serde_json::to_vec(&report) else {
        let _ = writeln!(out, "USB card: end");
        return;
    };
    let _ = writeln!(
        out,
        "USB card: begin {} {:08x}",
        bytes.len(),
        crc32(0, &bytes)
    );
    for row in bytes.chunks(64) {
        use std::fmt::Write as _;
        let mut line = String::with_capacity(2 * row.len());
        for byte in row {
            let _ = write!(line, "{byte:02x}");
        }
        let _ = writeln!(out, "USB card: {line}");
    }
    let _ = writeln!(out, "USB card: end");
}

/// Writes the framebuffer as hexadecimal lines for host-side inspection.
pub fn dump_frame(plane: &[u8]) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "USB frame: begin {}", plane.len());
    for row in plane.chunks(64) {
        let mut line = String::with_capacity(2 * row.len());
        for byte in row {
            line.push_str(&format!("{byte:02x}"));
        }
        let _ = writeln!(out, "USB frame: {line}");
    }
    let _ = writeln!(out, "USB frame: end");
}

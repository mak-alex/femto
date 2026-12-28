# Diagnostics

## Picco USB console and memory

The USB Serial/JTAG console accepts newline-terminated commands from a physically connected host without authentication. There is no network command listener. Only one host process should own the console at a time.

| Command | Effect |
| --- | --- |
| `folioink status` | Reports page, page count, menu state, memory, library size or scan progress, last scan cache hits and milliseconds, plus FB2 indexing progress while active |
| `folioink card` | Counts supported books and reports OPUB headers for up to two samples outside `/sdcard/folioink` without changing the card or library |
| `folioink storage` | Saves reading state, then restarts into [USB storage](picco-firmware.md#usb-storage) with read and write access to the entire SD card until ejected |
| `folioink next`, `prev`, `select`, `back` | Injects the event on the same path as physical controls |
| `folioink tap X Y` | Injects a tap at reader-view coordinates |
| `folioink drag X1 Y1 X2 Y2` | Classifies a swipe from its start and end points in the current view, including edge gestures |
| `folioink type TEXT` | Enters text into the on-screen keyboard field that is open |
| `folioink choose TEXT` | Activates the entry of the current menu whose label starts with the text, opening the root menu first when reading |
| `folioink frame` | Dumps the last presented framebuffer as hexadecimal lines |
| `folioink put LEN CRC32 PATH` | Receives a file below `/sdcard/folioink` |
| `folioink ls [PATH]`, `folioink rm PATH` | Lists a directory (at most 256 entries) or removes a file below `/sdcard/folioink` |
| `folioink power`, `folioink swipe next`, `folioink swipe prev` | Injects the power button or a swipe |
| `folioink swipe up`, `folioink swipe down`, `folioink hold` | Injects a reading gesture: a vertical swipe or a touch held in place |
| `folioink switch` | Injects a move of the side switch |
| `folioink awake` | Suppresses automatic sleep until restart; deep sleep disconnects USB and needs the power button to wake. Automatic sleep is also suppressed while a USB host is connected |
| `folioink turns COUNT SECONDS` | Turns that many pages forward, one every so many seconds, as inputs: a reader unplugged after the command reads by itself, so a discharge can be measured without anyone turning pages |
| `folioink battery SECONDS` | Behaves for that long as with no USB host attached: the reader takes itself off the USB bus, so the processor may sleep between polls, and when the time is up it attaches again and restarts. `power.log` gets a line at each end, and the second gives the figures for the time between. Automatic sleep applies as on battery unless `folioink awake` was sent first. The power-management lock table (`esp_pm_dump_locks`) as the time begins and ends, the second with each task's share of the processor in between, goes to `power-modes-before.txt` and `power-modes.txt`: the differences say what held the processor awake. A reader that sleeps this way needs the power button |
| `folioink sleep SECONDS` | Sleeps as the power button would and wakes unaided after the given time, at least 5 seconds. If the wake fails, only the power button brings the reader back |
| `folioink cat PATH` | Prints the last 16 KiB of a text file below `/sdcard/folioink`, one log line per line, each cut to 200 bytes |
| `folioink tasks` | Logs each task's lowest stack headroom in bytes and its share of processor time since the previous report, out of 200% for the two cores, then the power-management locks and the time spent in each power mode since start |
| `folioink fault` | Panics, to test the crash record; the reader restarts |
| `folioink relay` | Makes tailnet sessions opened afterwards discard direct datagrams other than STUN until restart, so that peers are reached through relays only |
| `folioink reboot` | Restarts the application |
| `folioink update` | Installs the firmware package waiting on the card; see [Updates](picco-firmware.md#updates) |

In the 480 × 800 portrait view, `python3 scripts/picco-console.py drag 240 791 244 621` goes Home and `drag 10 325 160 330` goes Back. Try `drag 10 430 10 334` to raise warmth by two steps or `drag 473 430 472 334` to raise brightness by two steps. While reading, `tap 475 20` toggles the bookmark in the top right corner. These commands exercise coordinate classification and navigation. Only a real contact tests the touch controller and continuous frontlight changes while the finger moves.

Commands that take a file path accept only relative paths without empty, `.` or `..` components, control characters or backslashes, so they cannot leave `/sdcard/folioink`. Anyone with USB access can therefore read the directory listing and replace books, fonts and configuration there, which is the same access as removing the card. Uploads are limited to 256 MiB, arrive in 2,048-byte chunks that the device acknowledges individually because the driver drops bytes when its receive ring overflows, and are published by rename only after the CRC-32 matches. A reader poll blocks while a file command runs.

`python scripts/picco-console.py next` sends a page-turn command followed by a status query; `put SOURCE DESTINATION`, `ls`, `rm`, `tap`, `reboot` and `frame OUTPUT.png` wrap the other commands. The port is found automatically when exactly one Picco is connected. `--expect-page N` makes an unexpected page fail the command. The tool does not change modem control lines or reset the device. A status reply or framebuffer capture proves software processing; it does not prove that pixels appeared correctly on the panel. Menu navigation can change settings through the ordinary UI. A framebuffer capture taken while a catalog request is in flight stalls that request until its deadline: on a Picco, three of three requests with a capture in progress failed and five of five without one succeeded. The cause is not established. Capture after the request has finished.

`scripts/picco-flash [IMAGE]` writes an application image to the app slot at `0xE0000` and restarts the device with a watchdog reset; it writes nothing outside that slot.

If a status response stalls, the host repeats only the read-only status query at most twice, within the original timeout. Navigation and file writes are never resent by this retry.

Send UTF-8 labels to `choose` and `type`, for example `python3 scripts/picco-console.py choose Библиотека` from the reading view. The last completed scan time includes directory traversal and the cache update. While `scanning` is true, `books` counts discovered books. Otherwise it reports the current library size, including cached entries loaded at startup. `hits` and `ms` reset at boot.

Run `python3 scripts/picco-console.py --timeout 40 card` to inventory the [rest of the card](picco-firmware.md#sd-card-and-reading-state). The read-only command counts files with supported extensions in `books` and reports the OPUB subset in `opub` and by top-level directory in `folders`. These are candidate files. A library scan checks whether each book can be read.

The command samples at most two OPUBs and reads up to 100 header bytes from each. It reports relative paths, header types and `size_bytes`. For a BFPE file, `version_bytes` contains the four bytes preceding the marker (normally `[0,1,0,3]`). The `size_matches` field compares the declared 32-bit length at byte 96 with the file size. A missing field value appears as `null`. A nonzero error count or a true `truncated` flag can mean a partial inventory. The host checks the length and CRC-32 before printing JSON.

On ESP32-S3 an inherited USB interrupt mask can include BUS_RESET. The ESP-IDF 5.5.2 driver adds RX to that mask but only services RX and TX. Before first installation the firmware masks inherited enables, leaving the raw FIFO flags intact. Following an interrupt watchdog reset it skips installing the diagnostic driver for that session so reading can continue. The next normal restart enables the console again.

The parser retains at most 192 bytes per line and discards overlong input through the next line ending. Each reader poll consumes at most 32 bytes and returns at most one command. Host requests have a timeout. ESP-IDF 5.5.2 nonblocking VFS reads require the installed driver's RX ring; the default polling console does not provide it.

Each redraw logs input handling, rendering, panel update and state-save times in milliseconds.

The firmware logs `Book visible` after presenting a book selected from the library. The elapsed milliseconds start at the selection input. The chapter and page indices start at zero. `background=true` means the FB2 section index was still pending at presentation. While indexing, `status` logs `FB2 background` with bytes processed, total bytes of work and elapsed milliseconds. For a compressed book, the byte count includes extraction and the XML scan, so the total is twice the uncompressed size. `FB2 indexed` reports the elapsed time from worker startup through handoff. The host status command echoes these log lines on standard error. The `Page` timing log uses one-based page numbers.

Startup and ten-second runtime reports include free bytes, largest free block, and minimum free bytes for internal RAM and PSRAM separately. The stack low-water mark reports minimum unused bytes for the main reader task. Its allocation is 64 KiB, and ESP-IDF's end-of-stack watchpoint is enabled. Other tasks have separate stacks; these reports do not measure them. The first physical boot with the previous 16 KiB allocation overflowed during layout and reported an apparent allocation failure despite available PSRAM.

## Crash record

The Picco appends one line to `/sdcard/folioink/crash.log` when it panics (thread, source location and message), and at a start that follows a panic or processor exception, a watchdog or a brownout. When its main routine stops with an error the card is already unmounted, so the error is kept in memory that a restart preserves and the next start writes the line. The reader then restarts; after stopping at three starts in a row with no input handled between them it sleeps until the power button is pressed instead, so that a fault which returns at every start cannot empty the battery. Before this the reader stayed powered with nothing reading its buttons. On the tested Picco two requested stops each restarted it and were recorded as the first and second in a row, and a stop after a page turn was recorded as the first again. A fault that restarts the processor without running Rust code, such as a watchdog, leaves only the line written at the next start. Each line carries the firmware version, seconds since start and the Unix time when the clock was set. Past 64 KiB the file becomes `crash.old` and a new one starts. Writing fails silently, since the card may be what failed. `folioink cat crash.log` prints it over USB and `folioink fault` produces a panic to test it; on the tested Picco that panic and the restart after it were both recorded, and the book reopened on its page.

## Power record

The Picco appends a line to `/sdcard/folioink/power.log` at each start, every ten minutes while awake, and before each sleep: the battery voltage, the charge estimate and charger state, the share of the time since the previous line that the processor spent in light sleep, in how many sleeps over how many seconds, the share for which the radio was kept awake between beacons, the pages turned since that line, the frontlight brightness, and the Wi-Fi state. The line for a start says why it happened: power on, a wake by the power button or the timer, a requested restart, a reset over USB, or a fault. With the firmware version, seconds since start and Unix time that every record line carries, a day of ordinary reading gives the discharge per hour awake and per hour asleep without instruments. Rotation is as for the crash record. The reset that ends an installation over USB is reported as power on. On 2026-11-24 a Picco recorded a start, a sleep and a wake by the timer across a 20-second timed sleep; no discharge figures have been taken from the file yet.

### Checking for an unexpected wake

On battery, leave a reading page open for a minute so the processor can enter automatic light sleep. Press and release the power button. Leave the reader untouched for several minutes, then wake it with the same button. Reconnect USB and run `folioink cat power.log`. The next start after `sleep` should say `wake by the power button`. Repeat with inactivity sleep and USB disconnected. A timer wake in either case is unexpected. A fault or restart points to a different problem, so check `crash.log` as well.

As a separate USB test, `folioink sleep 20` explicitly arms the timer. Expect a disconnect followed by `wake by the timer` after about 20 seconds. Before deep sleep the firmware stops automatic light sleep, clears its wake sources, and enables the power button plus any explicitly requested timer.

## Network diagnostics

`Network::diagnostics()` returns an allocation-free snapshot under the network owner's existing exclusive access. Host applications can call `host_runtime::Runtime::diagnostics()`, which takes the control worker's authorization lock. Picco emits `Tailnet diagnostics: ...` at most once per 30 seconds during successful active polling. A stopped or failing poll loop can prevent that line; absence of a line does not establish inactivity.

The snapshot contains counters and queue sizes. It contains no keys, addresses, peer identifiers, URLs, credentials, book text, or packet payloads. Counts and queue sizes still reveal activity. No diagnostic listener or remote endpoint is enabled.

| Field | Meaning |
| --- | --- |
| `receive_calls` | Calls to `Network::receive`, before clock and packet checks |
| `receive_rejected` | Calls that return any error, including capacity, clock, policy or protocol errors |
| `send_accepted` | Packets accepted by the transport callback; this does not prove remote delivery |
| `send_would_block` | Callback backpressure events; the packet remains queued |
| `send_errors` | Other callback errors; probe discard and application retry behavior remain unchanged |
| `outgoing_packets`, `incoming_packets` | Current queue occupancy |
| `outgoing_capacity_bytes`, `incoming_capacity_bytes` | Sum of allocated packet-buffer capacities in each queue |
| `tcp_connections` | Current owned TCP connection count |

Counters saturate at `u64::MAX`. They survive disconnects and reset when a new network owner is constructed. Queue values are sampled at the call; the snapshot does not poll, expire, or change authorization. Rejected receives are not an authentication-failure count. Successful receives can be control packets or keepalives and do not imply application delivery. Oversized UDP datagrams rejected by the socket adapter never reach `Network::receive`; per-poll `socket_network::PollStats` records those rejections separately.

Queue capacity excludes container nodes, allocator metadata, TCP buffers, cryptographic state, relay workers and decoder allocations. It is not a heap estimate. Repeated backpressure with a persistent outgoing queue indicates that the adapter is not accepting output. Rising send errors indicate callback failures. An increasing receive-rejection count requires inspection of the relevant protocol or resource checks; it does not identify an attacking peer.

The shared socket poller uses `UdpTransport::receive_into` with one 1,537-byte buffer per polling call. Each datagram is processed before the buffer is reused. The extra byte preserves oversized-datagram rejection. The allocating `receive` API remains available to callers that retain packets. The change removes the prior allocation and copy for each datagram in the shared poller; it does not eliminate allocations in cryptographic or application processing.

An input event the reader could not carry out, such as `folioink choose` naming an entry the current menu does not have, is logged as `Input failed: REASON`; the reader then shows the root menu with that message. Reopening a catalog that is already loaded shows it without a request and without a `Catalog view updated` line.

The station logs `Wi-Fi link ended: reason N at S dBm` when a connection attempt or the link ends, with the ESP-IDF reason code, and the time service logs `Clock set from the time server` for each sample.

Picco also logs, at information level, `Connection to HOST: lookup, TCP, TLS` times for every outgoing connection, `Tailnet connection to HOST: N ms` for each tailnet stream (including a join it waited for), `Tailnet peer KEY: route, session` when the route or session state of a peer in use changes, `Tailnet home relay: REGION` when the home relay changes, and `Tailnet packet: ...` for each handshake or discovery packet sent or received. `Network::take_trace()` holds the last 64 of those packets for other hosts.

use folioink_picco_board::input::Turn;
use folioink_reader::{
    controller::{Effect, Reader, ReaderStartup},
    document::Document,
    journal::StateJournal,
    layout::{Font, Fonts},
    state::{Library, ReaderState},
    ui::{Language, ReaderUi},
};
use std::time::{Duration, Instant};
#[cfg(not(esp_idf_mbedtls_hardware_sha))]
compile_error!("Picco book hashing requires CONFIG_MBEDTLS_HARDWARE_SHA=y");
#[cfg(feature = "bluetooth")]
mod bluetooth;
mod catalog;
mod clock;
mod console;
pub mod control;
mod crash;
pub mod identity;
mod input;
mod light_command;
pub mod network;
mod nvs;
mod panel;
mod power;
pub mod relay;
pub mod relay_transport;
mod services;
mod setup;
mod storage;
pub mod tailnet;
mod tailnet_http;
mod tailnet_menu;
mod tailnet_rotation;
mod tailnet_tls;
mod threads;
mod transfer;
mod update;
mod usb;
mod usb_session;
mod wifi;
mod workshop_http;

const LIBRARY_LIMIT: usize = 512;

/// A cache hit can take the very first poll straight into synchronous XML
/// indexing. Compressed books also pay for extraction to the card.
fn show_opening_immediately(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    // Avoid an extra e-paper refresh for short books.
    let threshold = if ext.eq_ignore_ascii_case("fbz")
        || ext.eq_ignore_ascii_case("zip") && folioink_reader::document::is_book(path)
    {
        128 * 1024
    } else if ext.eq_ignore_ascii_case("fb2") {
        1024 * 1024
    } else {
        return false;
    };
    path.metadata().is_ok_and(|file| file.len() >= threshold)
}

fn main() {
    esp_idf_svc::sys::link_patches();
    let storage_result = usb::boot();
    esp_idf_svc::log::EspLogger::initialize_default();
    log::info!("Book SHA-256 backend: {}", folioink_reader::hashing::BACKEND);
    report_heap("boot");
    crash::install();
    if let Err(error) = run(storage_result) {
        log::error!("Reader stopped: {error}");
        crash::recover(&error);
    }
    loop {
        std::thread::sleep(Duration::from_secs(10));
    }
}

fn report_heap(stage: &str) {
    heap_lines(stage, |line| log::info!("{line}"));
}

fn heap_lines(stage: &str, mut line: impl FnMut(std::fmt::Arguments<'_>)) {
    use esp_idf_svc::sys;
    let stack_free = unsafe { sys::uxTaskGetStackHighWaterMark(core::ptr::null_mut()) };
    line(format_args!("Stack {stage}: minimum_free={stack_free}"));
    for (kind, caps) in [
        ("internal", sys::MALLOC_CAP_INTERNAL | sys::MALLOC_CAP_8BIT),
        ("psram", sys::MALLOC_CAP_SPIRAM | sys::MALLOC_CAP_8BIT),
    ] {
        let (free, largest, minimum) = unsafe {
            (
                sys::heap_caps_get_free_size(caps),
                sys::heap_caps_get_largest_free_block(caps),
                sys::heap_caps_get_minimum_free_size(caps),
            )
        };
        line(format_args!(
            "Heap {stage} {kind}: free={free} largest={largest} minimum={minimum}"
        ));
    }
}

/// Logs each task's lowest stack headroom in bytes and its share of
/// processor time since the previous report, out of 200% for two cores.
fn report_tasks(previous: &mut std::collections::BTreeMap<u32, u32>) {
    for line in task_shares(previous) {
        log::info!("{line}");
    }
}

/// Each task's free stack and its share of the processor time since the
/// last call with the same record, a line for each.
fn task_shares(previous: &mut std::collections::BTreeMap<u32, u32>) -> Vec<String> {
    use esp_idf_svc::sys;
    let mut lines = Vec::new();
    let mut tasks = vec![sys::TaskStatus_t::default(); 48];
    let mut total = 0;
    let count =
        unsafe { sys::uxTaskGetSystemState(tasks.as_mut_ptr(), tasks.len() as u32, &mut total) };
    tasks.truncate(count as usize);
    let elapsed = total
        .wrapping_sub(previous.insert(0, total).unwrap_or(0))
        .max(1);
    tasks.sort_by_key(|task| task.xTaskNumber);
    for task in &tasks {
        let name = unsafe { std::ffi::CStr::from_ptr(task.pcTaskName) }.to_string_lossy();
        let ran = task.ulRunTimeCounter.wrapping_sub(
            previous
                .insert(task.xTaskNumber, task.ulRunTimeCounter)
                .unwrap_or(0),
        );
        lines.push(format!(
            "Task {name}: stack_free={} cpu={:.1}%",
            task.usStackHighWaterMark,
            100.0 * f64::from(ran) / f64::from(elapsed)
        ));
    }
    lines.push(format!("Tasks: {count} over {} ms", elapsed / 1000));
    lines
}

/// Names the book being opened at startup until its first page is shown.
const OPENING_MARKER: &str = "/sdcard/folioink/.opening";
/// How long after the last input the loop polls a menu promptly before
/// waiting longer for input, as on a reading page.
const MENU_ATTENTION: Duration = Duration::from_secs(30);
/// How long a tailnet session nothing uses stays open. An open session keeps
/// the radio awake and the processor from sleeping, and opening one again
/// takes about ten seconds of the same, so holding one for longer than that
/// only pays when a request follows; half a minute covers requests made one
/// after another, such as sync on opening a book and then a catalog page.
const TAILNET_IDLE: Duration = Duration::from_secs(30);

/// The built-in specimen has no path and must not displace the last real
/// book in the journal when the library is open after a USB transfer.
fn record_book_position(reader: &mut Reader) {
    if reader.document.source_path().is_some() {
        // Monotonic access order until RTC/network time is available.
        let access = reader
            .state
            .books
            .values()
            .map(|book| book.last_opened)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        reader.record_position(access);
    }
}

fn run(storage_result: Option<usb_session::Outcome>) -> Result<(), String> {
    let mut awake = power::Awake::open()?;
    let mut screen = panel::open()?;
    crash::note_restart();
    // The input task above keeps its internal stack; workers started from
    // here on get theirs in external RAM.
    threads::use_external_stacks()?;
    if screen.storage.is_some() {
        services::import_from_card();
    }
    report_heap("peripherals");
    let mut candidates = Vec::new();
    let mut journal = None;
    let mut state = ReaderState::default();
    if screen.storage.is_some() {
        match StateJournal::open("/sdcard/folioink") {
            Ok((store, saved)) => {
                journal = Some(store);
                state = saved;
            }
            Err(error) => log::error!("State unavailable; saving disabled: {error}"),
        }
    }
    // Capture a Home swipe before lighting the screen. Opening a book can
    // span multiple input generations. Keep USB handoff screens in control.
    let startup_home = if storage_result.is_none() {
        Some(screen.capture_startup_home(orientation(state.rotation))?)
    } else {
        None
    };
    let fonts = load_fonts(screen.storage.is_some(), state.font_family.as_deref())?;
    // Device geometry is fixed even if a state file came from a host viewport.
    let (width, height) = orientation(state.rotation).dimensions();
    state.layout.width = width as u32;
    state.layout.height = height as u32;
    if let Err(error) = screen.set_light(state.frontlight.brightness, state.frontlight.warmth) {
        log::warn!("Startup frontlight unavailable: {error}");
    }
    let check_card = storage_result == Some(usb_session::Outcome::IoError);
    let mut library = if screen.storage.is_some() && !check_card {
        match Library::load_cached("/sdcard/folioink", LIBRARY_LIMIT) {
            Ok(library) => library,
            Err(error) => {
                log::warn!("Library cache unavailable: {error}");
                Library::default()
            }
        }
    } else {
        Library::default()
    };
    let new_library = screen.storage.is_some() && library.entries.is_empty();
    // The host may have replaced or removed the old book. Keep its saved
    // position, but don't spend time opening a stale path before the scan.
    let after_transfer = storage_result.is_some_and(usb_session::Outcome::card_may_have_changed);
    if !after_transfer && let Some(entry) = library.recent(&state).first() {
        candidates.push((entry.path.clone(), true));
    }
    if screen.storage.is_some() && !after_transfer {
        for path in [
            "/sdcard/folioink/book.epub",
            "/sdcard/folioink/book.txt",
            "/sdcard/folioink/book.fb2",
            "/sdcard/folioink/book.fb2.zip",
            "/sdcard/folioink/book.fbz",
        ] {
            let path = std::path::PathBuf::from(path);
            if !candidates.iter().any(|(existing, _)| existing == &path) {
                candidates.push((path, false));
            }
        }
    }
    // A marker left by the previous start means its book never finished
    // opening, most likely because it reset the device. Skip that book once
    // so one bad file cannot keep the reader from starting.
    let failed_open = std::fs::read_to_string(OPENING_MARKER).ok();
    if let Some(path) = &failed_open {
        log::warn!("Previous start did not finish opening {path}; skipping it");
        candidates.retain(|(candidate, _)| candidate.as_os_str() != path.as_str());
        let _ = std::fs::remove_file(OPENING_MARKER);
    }
    report_heap("before layout");
    // Chapter page indexes are recorded per firmware build, because layout
    // code may differ between builds.
    let index_store = screen.storage.is_some().then(|| {
        let build = unsafe { (*esp_idf_svc::sys::esp_app_get_description()).app_elf_sha256 };
        let salt: String = build.iter().map(|byte| format!("{byte:02x}")).collect();
        folioink_reader::page_index::IndexStore::new("/sdcard/folioink/.index", &salt)
    });
    let (mut reader, resumed) = startup_reader(&mut screen, fonts, state, candidates, index_store)?;
    report_heap("reader ready");
    if !after_transfer
        && screen.storage.is_some()
        && !library
            .entries
            .iter()
            .any(|entry| entry.metadata.id == reader.document.metadata.id)
    {
        match Library::load_cached("/sdcard/folioink", LIBRARY_LIMIT) {
            Ok(updated) => library = updated,
            Err(error) => log::warn!("Library cache refresh unavailable: {error}"),
        }
    }
    let mut ui = ReaderUi::default();
    let first_language = if cfg!(feature = "russian") {
        Language::Russian
    } else {
        Language::English
    };
    ui.set_language(reader.state.ui_language.unwrap_or(first_language));
    if screen.storage.is_some() {
        let path = std::path::PathBuf::from("/sdcard/folioink/dictionary.ifo");
        let mut paths = match folioink_reader::dictionary::discover("/sdcard/folioink/dictionaries") {
            Ok(paths) => paths,
            Err(error) => {
                log::warn!("Dictionary discovery failed: {error}");
                Vec::new()
            }
        };
        if path.is_file() {
            paths.push(path.clone());
        }
        if let Err(error) =
            ui.configure_dictionaries(paths, reader.state.dictionary_name.as_deref())
        {
            log::warn!("Dictionary configuration failed: {error}");
            if path.is_file() {
                ui.set_dictionary_path(Some(path));
            }
        }
    }
    let catalog_settings = services::Catalog::load();
    let sync_settings = services::Kosync::load();
    // A service routed through the tailnet opens the session when it is used.
    let (catalog_tailnet, sync_tailnet) = (
        catalog_settings.uses_tailnet(),
        sync_settings.uses_tailnet(),
    );
    let mut catalog = match catalog_settings.menu() {
        Ok(catalog) => catalog,
        Err(error) => {
            log::warn!("Catalog unavailable: {error}");
            None
        }
    };
    // An absent or incomplete custom address must not hide public sources.
    if catalog.is_none() {
        catalog = Some(catalog::CatalogMenu::presets("/sdcard/folioink".into()));
    }
    ui.set_catalog_available(true);
    // Sync is offered once an account is set; an incomplete draft is not an error.
    let mut kosync = sync_settings
        .settings()
        .ok()
        .map(folioink_kosync::session::Session::new);
    ui.set_kosync_available(kosync.is_some());
    ui.set_tailnet_available(true);
    ui.set_rotation_available(true);
    ui.set_page_buttons_available(true);
    ui.set_gestures_available(true);
    ui.set_refresh_available(true);
    ui.set_device_available(true);
    ui.set_battery(screen.battery().and_then(|sample| sample.percentage));
    ui.set_device_status(&format!(
        "{} | {}",
        battery_label(screen.battery(), ui.language()),
        wifi_label(screen.wifi_label(), ui.language())
    ));
    ui.set_sleep_available(journal.is_some());
    ui.set_firmware(&update::running());
    if screen.storage.is_some() {
        ui.set_font_families(folioink_reader::fontset::families(std::path::Path::new(FONTS)));
    }
    let mut updater = update::Updater::new();
    // One automatic check per start, once the network and clock allow it.
    let mut update_checked = false;
    let mut update_drawn = Instant::now();
    ui.set_update(Some(updater.view(ui.language())));
    let choose_book = !resumed && !library.entries.is_empty();
    ui.set_library(library);
    if screen.storage.is_some() {
        ui.configure_games("/sdcard/folioink".into());
        ui.configure_library_scan("/sdcard/folioink".into(), LIBRARY_LIMIT)
            .map_err(|e| e.to_string())?;
    }
    if choose_book || failed_open.is_some() || new_library || storage_result.is_some() {
        ui.open_library();
    }
    if usb_session::auto_scan(storage_result, new_library)
        && screen.storage.is_some()
        && failed_open.is_none()
        && let Err(error) = ui.rescan_library()
    {
        log::warn!("Initial library scan failed: {error}");
    }
    if failed_open.is_some() {
        ui.show_error(
            ui.language()
                .tr3(
                    "Не удалось открыть последнюю книгу",
                    "The last book did not open",
                    "Соңғы кітап ашылмады",
                )
                .into(),
        );
    }
    if let Some(outcome) = storage_result {
        log::info!("USB storage returned: {outcome:?}");
        if let Some(warning) = usb::warning(outcome, ui.language()) {
            ui.show_error(warning.into());
        }
    }
    if let Err(error) = screen.set_light(
        reader.state.frontlight.brightness,
        reader.state.frontlight.warmth,
    ) {
        log::warn!("{error}");
        ui.open();
        ui.show_error(error);
    }
    let mut setup = setup::Setup::default();
    if check_card && screen.storage.is_some() {
        setup.review_card(&mut screen, &mut ui)?;
    }
    let allow_home = ui.error_message().is_none();
    let showing_home = allow_home && startup_home.as_ref().is_some_and(|home| home.pending());
    if showing_home {
        ui.home(&mut reader).map_err(|e| e.to_string())?;
    }
    let mut plane =
        vec![255; folioink_picco_board::PLANE_BYTES * if cfg!(feature = "grayscale") { 2 } else { 1 }];
    render(&mut reader, &ui, &mut plane)?;
    screen.set_full_refresh_interval(reader.state.full_refresh_interval);
    screen.present_oriented(&plane, orientation(reader.state.rotation))?;
    // A swipe completed during the final render or the e-paper refresh
    // still belongs to this start. Never replay one already shown.
    let home_during_refresh =
        startup_home.is_some_and(|home| home.finish()) && allow_home && !showing_home;
    // The book opened and its page is on the panel.
    let _ = std::fs::remove_file(OPENING_MARKER);
    log::info!(
        "Reader ready: {} pages; GPIO21 previous, GPIO9 next",
        reader.page_count()
    );
    let idle_epoch = Instant::now();
    let mut idle =
        folioink_picco_board::idle::Idle::new(0, reader.state.idle_sleep.minutes() * 60 * 1000);
    let mut heap_report = Instant::now();
    let mut console = console::Console::open();
    let (mut turning_forward, mut preparing) = (true, true);
    let mut stay_awake = false;
    // A sleep asked for over USB, and how long it lasts.
    let mut timed_sleep = None::<Duration>;
    let mut carry = home_during_refresh.then_some(input::Event::Home);
    let mut dirty = false;
    let (mut light_redraw, mut light_save) = (false, false);
    let mut last_input = Instant::now();
    let mut opening_since: Option<Instant> = None;
    let mut busy_since: Option<(Instant, bool)> = None;
    let mut power_log = crash::PowerLog::start(conditions(&screen, &reader.state));
    // The same jobs protect the radio against automatic shutdown, disruptive
    // settings changes and sleep. A hotspot owns the radio separately.
    macro_rules! network_work {
        () => {
            screen.catalog.is_busy()
                || updater.is_busy()
                || kosync.as_ref().is_some_and(|sync| sync.is_busy())
        };
    }
    macro_rules! attend {
        ($input:expr) => {
            let networking = network_work!() || screen.tailnet.driver().is_some();
            let settings_input = $input && setup.configuring_wifi();
            if let Some(wifi) = screen.wifi() {
                power_log.radio(wifi.maintain(networking, settings_input));
            }
        };
    }
    // How sync requests reach their server: directly, or through the tailnet
    // for the origins the settings route there.
    macro_rules! sync_transport {
        () => {{
            let session = screen.tailnet.session();
            std::sync::Arc::new(move |origins: &[String]| {
                let refs: Vec<_> = origins.iter().map(String::as_str).collect();
                Ok(Box::new(folioink_catalog::routing::Routed::new(
                    network::Transport,
                    tailnet_http::Transport(session.clone()),
                    &refs,
                )?) as Box<dyn folioink_catalog::http::Transport>)
            })
        }};
    }
    // Processor time per task at the last report, to report shares since.
    let mut task_times = std::collections::BTreeMap::new();
    // The book automatic sync has compared with the server since it opened.
    let mut reconciled = None::<String>;
    // A sleep that waits, behind the sleep page already shown, for the
    // reading position to reach the sync server: when the timer should wake
    // the reader, and a checksum of that page.
    let mut retiring = None::<(Option<Duration>, u32)>;
    // Pages still to turn unaided, how often, and when the next is due.
    let mut turns = None::<(u16, Duration, Instant)>;
    // Until when an attached USB host is treated as absent.
    let mut unhosted = None::<Instant>;
    // Processor time per task when that began.
    let mut window_tasks = std::collections::BTreeMap::new();
    // Nothing is in progress, so the loop can wait longer for input, which
    // ends the wait at once; each pass wakes the processor from light sleep.
    // What is left to a quiet pass is counted in seconds or more: joining
    // Wi-Fi again, the sleep timer, and the records of power use.
    let mut quiet = false;
    loop {
        let wait_ms = if quiet {
            1000
        } else if ui.is_scanning() {
            1
        } else {
            10
        };
        screen.wait_event(Duration::from_millis(wait_ms));
        screen.poll_wifi();
        // A carried event is handled before any new console command is read.
        let command = if carry.is_some() {
            None
        } else {
            console.poll()
        };
        let mut chosen = String::new();
        let mut update_now = false;
        let mut storage_command = false;
        let diagnostic_event = command.and_then(|command| {
            use folioink_picco_board::console::Command;
            // A typed string or a selected row can contain a credential.
            match &command {
                Command::Status => {}
                Command::Type(_) => log::info!("USB command: Type"),
                Command::Choose(_) if setup.transferring() => log::info!("USB command: Choose"),
                command => log::info!("USB command: {command:?}"),
            }
            match command {
                Command::Status => {
                    let (books, hits, elapsed) = ui.scan_stats();
                    let books = ui.scanning_books().unwrap_or(books);
                    console.status(
                        reader.page_index(),
                        reader.page_count(),
                        ui.is_open(),
                        (books, hits, elapsed, ui.is_scanning()),
                        reader.document.book_index_progress(),
                    );
                    None
                }
                Command::Next => Some(input::Event::Turn(Turn::Next)),
                Command::Previous => Some(input::Event::Turn(Turn::Previous)),
                Command::Select => Some(input::Event::Select),
                Command::Back => Some(input::Event::Back),
                Command::Power => Some(input::Event::Power),
                Command::Awake => {
                    stay_awake = true;
                    log::info!("USB awake: automatic sleep suppressed until restart");
                    None
                }
                Command::Battery(seconds) => {
                    unhosted = Some(Instant::now() + Duration::from_secs(seconds.into()));
                    power_log.line("test on battery", conditions(&screen, &reader.state));
                    if let Some(report) = power::modes() {
                        let _ = std::fs::write("/sdcard/folioink/power-modes-before.txt", report);
                    }
                    task_shares(&mut window_tasks);
                    console::set_attached(false);
                    None
                }
                Command::Turns { count, every } => {
                    let every = Duration::from_secs(every.into());
                    turns = Some((count, every, Instant::now() + every));
                    None
                }
                Command::Sleep(seconds) => {
                    timed_sleep = Some(Duration::from_secs(seconds.into()));
                    None
                }
                Command::Fault => panic!("requested over USB"),
                Command::Tasks => {
                    report_tasks(&mut task_times);
                    power::report_modes();
                    None
                }
                Command::Relay => {
                    tailnet::RELAY_ONLY.store(true, std::sync::atomic::Ordering::Relaxed);
                    log::info!("USB relay: new tailnet sessions use relays only until restart");
                    None
                }
                Command::Swipe(turn) => Some(input::Event::Swipe(turn)),
                Command::Drag { from, to } => {
                    input::drag(orientation(reader.state.rotation), from, to)
                }
                Command::Slide { up } => Some(input::Event::Gesture(if up {
                    folioink_reader::ui::Gesture::SwipeUp
                } else {
                    folioink_reader::ui::Gesture::SwipeDown
                })),
                Command::Hold => Some(input::Event::Gesture(folioink_reader::ui::Gesture::Hold)),
                Command::Switch => Some(input::Event::Gesture(folioink_reader::ui::Gesture::Switch)),
                Command::Tap { x, y } => Some(input::Event::Tap { x, y }),
                Command::Type(text) => {
                    for character in text.chars() {
                        ui.type_char(character);
                    }
                    dirty = true;
                    None
                }
                Command::Choose(label) => {
                    chosen = label;
                    Some(input::Event::Choose)
                }
                Command::Frame => {
                    if setup.transferring() {
                        log::warn!("USB frame: unavailable during book transfer");
                    } else {
                        console::dump_frame(&plane);
                    }
                    None
                }
                Command::Reboot => unsafe { esp_idf_svc::sys::esp_restart() },
                Command::Card => {
                    console::dump_card();
                    None
                }
                Command::Storage => {
                    storage_command = true;
                    None
                }
                Command::Put { .. } | Command::List(_) | Command::Show(_) | Command::Remove(_) => {
                    console.files(&command);
                    updater.rescan();
                    ui.set_update(Some(updater.view(ui.language())));
                    None
                }
                Command::Update => {
                    update_now = true;
                    None
                }
            }
        });
        let event = carry
            .take()
            .or(diagnostic_event)
            .or_else(|| screen.event())
            .or_else(|| {
                let (left, every, due) = turns?;
                if left == 0 {
                    turns = None;
                    return None;
                }
                (Instant::now() >= due).then(|| {
                    turns = Some((left - 1, every, due + every));
                    input::Event::Turn(Turn::Next)
                })
            })
            .or_else(|| {
                screen
                    .remote_turn(&reader.state, !ui.is_open())
                    .map(input::Event::Turn)
            });
        // A press while the position is still being sent wakes the reader.
        if retiring.is_some() && event.is_some() {
            retiring = None;
            idle.activity(idle_epoch.elapsed().as_millis().min(u64::MAX as u128) as u64);
            if let Some(sync) = kosync.as_mut() {
                sync.cancel_and_wait(Duration::ZERO);
            }
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
            continue;
        }
        // Steps along either side change the LEDs immediately. Wait for
        // a pause before refreshing the light scale or writing the SD card.
        if event.is_none() && light_redraw && last_input.elapsed() >= Duration::from_millis(180) {
            dirty = true;
        }
        if event.is_none() && light_save && last_input.elapsed() >= Duration::from_millis(700) {
            light_save = false;
            if let Some(store) = &mut journal
                && let Err(error) = store.save(&reader.state)
            {
                log::error!("State save failed; saving disabled: {error}");
                journal = None;
                ui.set_sleep_available(false);
            }
        }
        // Text typed over USB changes the view without an input event.
        if event.is_none() && dirty {
            dirty = false;
            light_redraw = false;
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        let mut show_opening = false;
        if let Some(event) = event {
            idle.activity(idle_epoch.elapsed().as_millis().min(u64::MAX as u128) as u64);
            reader.document.prioritize_turn();
            crash::working();
            ui.set_battery(screen.battery().and_then(|sample| sample.percentage));
            ui.set_device_status(&format!(
                "{} | {}{}",
                battery_label(screen.battery(), ui.language()),
                wifi_label(screen.wifi_label(), ui.language()),
                updater
                    .notice(ui.language())
                    .map_or_else(String::new, |notice| format!(" | {notice}"))
            ));
            let previous_light = reader.state.frontlight;
            let previous_language = reader.state.ui_language;
            let previous_home = reader.state.home;
            let received = Instant::now();
            let effect = match event {
                input::Event::Power => ui.power(&mut reader),
                input::Event::Select => ui.select(&mut reader),
                input::Event::Back => ui.back(&mut reader),
                input::Event::EdgeBack => ui.edge_back(&mut reader),
                input::Event::Home if ui.is_device_open() => setup
                    .leave_for_home(&mut screen, &mut ui)
                    .map_err(folioink_reader::Error::Document)
                    .and_then(|()| ui.home(&mut reader)),
                input::Event::Home => ui.home(&mut reader),
                input::Event::Brightness(steps) => ui.adjust_brightness(&mut reader, steps),
                input::Event::Warmth(steps) => ui.adjust_warmth(&mut reader, steps),
                input::Event::Button(turn) => {
                    // By default the upper button turns pages forward and moves a
                    // menu selection up; each arrangement can be swapped.
                    let upper = turn == Turn::Previous;
                    let next = if ui.turns_pages() {
                        upper != reader.state.swap_page_buttons
                    } else {
                        upper == reader.state.swap_menu_buttons
                    };
                    ui.turn(&mut reader, next)
                }
                input::Event::Swipe(turn) => ui.swipe(&mut reader, turn == Turn::Next),
                input::Event::Gesture(gesture) => ui.gesture(&mut reader, gesture),
                input::Event::Turn(turn) => ui.turn(&mut reader, turn == Turn::Next),
                input::Event::Tap { x, y } => ui.tap(&mut reader, x.into(), y.into()),
                input::Event::Choose if setup.transferring() => ui
                    .choose(&mut reader, &chosen)
                    .map_err(|_| folioink_reader::Error::Document("Menu choice unavailable".into())),
                input::Event::Choose => ui.choose(&mut reader, &chosen),
            };
            // A settings change can precede the next book-page checkpoint by minutes.
            let language_changed = previous_language != reader.state.ui_language;
            if language_changed {
                ui.set_update(Some(updater.view(ui.language())));
            }
            if language_changed || previous_home != reader.state.home {
                if let Some(store) = &mut journal
                    && let Err(error) = store.save(&reader.state)
                {
                    log::error!("Preference save failed; saving disabled: {error}");
                    ui.set_sleep_available(false);
                    journal = None;
                }
                if journal.is_none() {
                    ui.show_error(
                        ui.language()
                            .tr3(
                                "Настройки не сохранены. Проверьте карту.",
                                "Settings not saved. Check the card.",
                                "Баптаулар сақталмады. Картаны тексеріңіз.",
                            )
                            .into(),
                    );
                }
            }
            screen.set_long_presses(ui.is_open());
            screen.set_full_refresh_interval(reader.state.full_refresh_interval);
            let mut effect = match effect {
                Ok(effect) => effect,
                Err(error) => {
                    log::warn!("Input failed: {error}");
                    ui.open();
                    ui.show_error(error.to_string());
                    Effect::Redraw
                }
            };
            if let Some(rotation) = ui.take_rotation_request() {
                if let Err(error) = ui.rotate(&reader, rotation) {
                    ui.show_error(error.to_string());
                }
                effect = Effect::Redraw;
            }
            if let Some(family) = ui.take_font_request() {
                let started = load_fonts(true, family.as_deref()).and_then(|fonts| {
                    ui.set_fonts(&reader, fonts, family)
                        .map_err(|e| e.to_string())
                });
                if let Err(error) = started {
                    ui.show_error(error);
                }
                effect = Effect::Redraw;
            }
            if let Some(event) = ui.take_device_event() {
                let network_busy = network_work!();
                if let Err(error) = setup.event(event, &mut screen, &mut ui, network_busy) {
                    ui.show_error(error);
                }
                effect = Effect::Redraw;
            }
            if let Some(event) = ui.take_tailnet_event() {
                if let Err(error) = screen.tailnet.event(event, &mut ui) {
                    ui.show_error(error);
                }
                effect = Effect::Redraw;
            }
            if let Some(event) = ui.take_catalog_event() {
                if let Some(catalog) = &mut catalog {
                    if catalog_tailnet
                        && catalog.uses_tailnet_for(event)
                        && let Err(error) = screen.tailnet.ensure()
                    {
                        ui.show_error(error);
                    }
                    let session = screen.tailnet.session();
                    catalog.set_transport_factory(std::sync::Arc::new(move |origins| {
                        let refs: Vec<_> = origins.iter().map(String::as_str).collect();
                        Ok(Box::new(folioink_catalog::routing::Routed::new(
                            network::Transport,
                            tailnet_http::Transport(session.clone()),
                            &refs,
                        )?))
                    }));
                    log::info!("Catalog event: {event:?}");
                    if let Err(error) = catalog.event(event, &mut screen.catalog, &mut ui) {
                        ui.show_error(error);
                    }
                    if catalog.take_wifi_request()
                        && let Err(error) = setup.open_wifi(&mut screen, &mut ui)
                    {
                        ui.show_error(error);
                    }
                    effect = Effect::Redraw;
                }
            }
            if let (Some(event), Some(sync)) = (ui.take_kosync_event(), kosync.as_mut()) {
                if sync_tailnet && let Err(error) = screen.tailnet.ensure() {
                    ui.show_error(error);
                }
                if let Err(error) = sync.event(event, &reader, &mut ui, sync_transport!()) {
                    ui.show_error(error);
                }
                effect = Effect::Redraw;
            }
            // Input that arrived during the last panel update is handled
            // before drawing again, so typing and repeated turns are not
            // held up by one refresh per event.
            if matches!(event, input::Event::Brightness(_) | input::Event::Warmth(_))
                && effect == Effect::Redraw
            {
                light_redraw = true;
                effect = Effect::Unchanged;
            }
            // A light step from a reading gesture changes no pixels.
            if effect != Effect::Redraw && ui.take_light_request() {
                let light = reader.state.frontlight;
                log::info!(
                    "Light: brightness {} warmth {}",
                    light.brightness,
                    light.warmth
                );
                if let Err(error) = screen.set_light(light.brightness, light.warmth) {
                    log::warn!("{error}");
                    reader.state.frontlight = previous_light;
                } else {
                    light_save = true;
                }
            }
            // Work this input started needs the radio awake for its first
            // packet; the drawing below would put that off by a second, and
            // a name lookup sent to a dozing radio has failed.
            attend!(true);
            // The usual 700 ms timer cannot fire inside the parser. Use the
            // tap's own redraw if it already moved the selection.
            if ui.is_opening() && opening_since.is_none() {
                opening_since = Some(received);
            }
            show_opening =
                busy_since.is_none() && ui.opening_path().is_some_and(show_opening_immediately);
            dirty |= effect == Effect::Redraw || show_opening;
            if dirty && !show_opening {
                carry = screen.event();
            }
            if dirty && carry.is_none() {
                dirty = false;
                light_redraw = false;
                if ui.take_light_request() {
                    let light = reader.state.frontlight;
                    if let Err(error) = screen.set_light(light.brightness, light.warmth) {
                        log::warn!("{error}");
                        reader.state.frontlight = previous_light;
                        ui.show_error(error);
                    }
                }
                let started = Instant::now();
                let handled = started - received;
                render(&mut reader, &ui, &mut plane)?;
                let rendered = started.elapsed();
                if show_opening {
                    screen.present_quick(&plane)?;
                    busy_since = Some((Instant::now(), true));
                } else {
                    screen.present(&plane)?;
                }
                let presented = started.elapsed();
                if !ui.is_open() && !ui.focus_on_saved_page(&reader) {
                    record_book_position(&mut reader);
                    light_save = false;
                    if let Some(store) = &mut journal
                        && let Err(error) = store.save(&reader.state)
                    {
                        log::error!("State save failed; saving disabled: {error}");
                        journal = None;
                        ui.set_sleep_available(false);
                    }
                }
                power_log.page();
                console.timing(format_args!(
                    "Page {}/{}: input {} ms, render {} ms, display {} ms, save {} ms",
                    reader.page_index() + 1,
                    reader.page_count(),
                    handled.as_millis(),
                    rendered.as_millis(),
                    (presented - rendered).as_millis(),
                    (started.elapsed() - presented).as_millis()
                ));
            }
        }
        if let Some(event) = event {
            match event {
                input::Event::Turn(turn) | input::Event::Swipe(turn) => {
                    turning_forward = turn == Turn::Next;
                }
                input::Event::Button(turn) => {
                    turning_forward = (turn == Turn::Previous) != reader.state.swap_page_buttons;
                }
                _ => {}
            }
            preparing = true;
        } else if preparing && !ui.is_open() && !ui.is_busy() {
            // Prepare the likely next page between inputs, then the opposite one.
            let levels = if cfg!(feature = "grayscale") { 4 } else { 2 };
            // Then index the rest of the chapter and the one after it.
            let prepared = reader
                .prepare_turn(turning_forward, levels)
                .and_then(|ran| Ok(ran || reader.prepare_turn(!turning_forward, levels)?))
                .and_then(|ran| Ok(ran || reader.index_step()?));
            // Nothing changes until the next input once both pages are ready
            // or preparation fails.
            match prepared {
                Ok(ran) => preparing = ran,
                Err(error) => {
                    log::warn!("Page preparation failed: {error}");
                    preparing = false;
                }
            }
        }
        if catalog.as_mut().is_some_and(|catalog| {
            let items = ui.menu_items(&reader);
            catalog.poll(&mut screen.catalog, &mut ui, items)
        }) {
            log::info!("Catalog view updated");
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        screen.tailnet.close_if_idle(
            (ui.is_tailnet_open() && last_input.elapsed() < MENU_ATTENTION)
                || retiring.is_some()
                || screen.catalog.is_busy()
                || kosync.as_ref().is_some_and(|sync| sync.is_busy()),
            TAILNET_IDLE,
        );
        if screen.tailnet.poll(&mut ui) {
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        if let Some(sync) = &mut kosync {
            let access = reader
                .state
                .books
                .values()
                .map(|book| book.last_opened)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            if sync.poll(&mut reader, &mut ui, access, |state| {
                journal
                    .as_mut()
                    .ok_or_else(|| std::io::Error::other("state journal unavailable"))?
                    .save(state)
            }) {
                render(&mut reader, &ui, &mut plane)?;
                screen.present(&plane)?;
            }
            if let Some(outcome) = sync.take_outcome() {
                log::info!("Sync: {outcome}");
            }
        }
        if ui.poll_scan() == Effect::Redraw {
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        if setup.poll(&mut screen, &mut ui) {
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        let navigated = ui.poll_navigation(&mut reader) == Effect::Redraw;
        // A new chapter has new neighbouring pages to prepare.
        preparing |= navigated;
        // Let Back cancel the open before the first synchronous parse.
        let opened = !show_opening
            && ui.is_opening()
            && threads::book_step(|| ui.poll_open(&mut reader)) == Effect::Redraw;
        if opened || navigated {
            if !ui.is_open() {
                record_book_position(&mut reader);
                if let Some(store) = &mut journal
                    && let Err(error) = store.save(&reader.state)
                {
                    log::error!("State save failed; saving disabled: {error}");
                    journal = None;
                    ui.set_sleep_available(false);
                }
            }
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
            if !ui.is_open()
                && let Some(start) = opening_since.take()
            {
                console.timing(format_args!(
                    "Book visible: {} ms, chapter={}, page={}, background={}",
                    start.elapsed().as_millis(),
                    reader.position().chapter,
                    reader.page_index(),
                    reader.document.indexing_book()
                ));
                preparing = true;
            }
        }
        if !ui.is_opening() {
            opening_since = None;
        }
        // Foreground input always wins. The worker hands over an already
        // validated index only between turns, with no display refresh.
        if event.is_none()
            && carry.is_none()
            && !ui.is_busy()
            && let Some((_, _, elapsed)) = reader.document.book_index_progress()
        {
            match reader.poll_book_index() {
                Ok(true) => {
                    preparing = true;
                    console.timing(format_args!(
                        "FB2 indexed: {} ms, sections={}",
                        elapsed.as_millis(),
                        reader.document.metadata.chapters.len()
                    ));
                }
                Ok(false) => {}
                Err(e) => {
                    log::warn!("FB2 index failed: {e}");
                    ui.open();
                    ui.show_error(
                        ui.language()
                            .tr3(
                                "Ошибка чтения книги. Проверьте файл.",
                                "Book indexing failed. Check the file.",
                                "Кітап оқылмады. Файлды тексеріңіз.",
                            )
                            .into(),
                    );
                    render(&mut reader, &ui, &mut plane)?;
                    screen.present(&plane)?;
                }
            }
        }
        if ui.poll_dictionary(&mut reader) == Effect::Redraw {
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        if ui.poll_preview(&mut reader) == Effect::Redraw {
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        let previous_rotation = reader.state.rotation;
        if ui.poll_reflow(&mut reader) == Effect::Redraw {
            render(&mut reader, &ui, &mut plane)?;
            if reader.state.rotation != previous_rotation {
                screen.present_oriented(&plane, orientation(reader.state.rotation))?;
            } else {
                screen.present(&plane)?;
            }
            reader.record_position(
                reader
                    .state
                    .books
                    .get(&reader.document.metadata.id)
                    .map_or(0, |book| book.last_opened),
            );
            if let Some(store) = &mut journal
                && let Err(error) = store.save(&reader.state)
            {
                log::error!("State save failed; saving disabled: {error}");
                journal = None;
                ui.set_sleep_available(false);
                ui.show_error(
                    ui.language()
                        .tr3(
                            "Не удалось сохранить вёрстку",
                            "Could not save layout",
                            "Бет пішімі сақталмады",
                        )
                        .into(),
                );
                render(&mut reader, &ui, &mut plane)?;
                screen.present(&plane)?;
            }
        }
        // The gray pass waits until input pauses, so rapid turns and menu
        // moves show the readable black-and-white frame without delay.
        if event.is_some() {
            last_input = Instant::now();
        } else if screen.is_unsettled()
            && !ui.is_busy()
            && last_input.elapsed() >= Duration::from_millis(350)
        {
            screen.settle(&plane)?;
        }
        // Pending work leaves the view in place. Mark it once the wait is
        // long enough to notice; the finished view replaces the mark.
        if !ui.is_busy() {
            busy_since = None;
        } else if let Some((since, shown)) = &mut busy_since {
            if !*shown && since.elapsed() >= Duration::from_millis(700) {
                *shown = true;
                render(&mut reader, &ui, &mut plane)?;
                screen.present_quick(&plane)?;
            }
        } else {
            busy_since = Some((Instant::now(), false));
        }
        let online = screen.wifi().is_some_and(|wifi| wifi.connected().is_some()) && clock::ready();
        // A parked station still permits automatic sync on opening or sleep.
        // The worker waits for the radio and clock, just like catalog requests.
        let can_sync = online
            || screen
                .wifi()
                .is_some_and(|wifi| wifi.is_idle() && wifi.can_connect());
        if reader.state.sync_automatically
            && can_sync
            && retiring.is_none()
            && !ui.is_opening()
            && reconciled.as_deref() != Some(reader.document.metadata.id.as_str())
            && let Some(sync) = kosync.as_mut()
            && !sync.is_busy()
        {
            reconciled = Some(reader.document.metadata.id.clone());
            if !sync_tailnet || screen.tailnet.ensure().is_ok() {
                let started = sync.reconcile(&reader, sync_transport!(), false);
                log::info!("Sync on opening: started={started}");
            }
        }
        if reader.state.check_updates && !update_checked && online && clock::ready() {
            update_checked = true;
            if update::Updater::checked_lately() {
                log::info!("Update check: nothing newer within the last day");
            } else {
                if let Err(error) = updater.check(true) {
                    log::warn!("Update check not started: {error}");
                }
                ui.set_update(Some(updater.view(ui.language())));
            }
        }
        let (update_changed, update_error) = updater.poll();
        // A download redraws its progress every few seconds at most.
        if updater.is_busy() && update_drawn.elapsed() >= Duration::from_secs(3) {
            update_drawn = Instant::now();
            if ui.set_update(Some(updater.view(ui.language()))) && ui.is_update_open() {
                render(&mut reader, &ui, &mut plane)?;
                screen.present(&plane)?;
            }
        }
        if update_changed {
            ui.set_update(Some(updater.view(ui.language())));
            if let Some(error) = update_error {
                ui.open();
                ui.show_error(error);
            }
            if ui.is_open() {
                render(&mut reader, &ui, &mut plane)?;
                screen.present(&plane)?;
            }
        }
        let install = std::mem::take(&mut update_now)
            || ui.take_update_request()
                && match updater.activate() {
                    Ok(update::Activation::Install) => true,
                    Ok(update::Activation::Started) => {
                        ui.set_update(Some(updater.view(ui.language())));
                        render(&mut reader, &ui, &mut plane)?;
                        screen.present(&plane)?;
                        false
                    }
                    Err(error) => {
                        ui.show_error(error);
                        render(&mut reader, &ui, &mut plane)?;
                        screen.present(&plane)?;
                        false
                    }
                };
        if install {
            // Recovery restarts into the new application, which resumes here.
            if let Some(store) = &mut journal {
                record_book_position(&mut reader);
                if let Err(error) = store.save(&reader.state) {
                    log::warn!("State save before update failed: {error}");
                }
            }
            let levels = if cfg!(feature = "grayscale") { 4 } else { 2 };
            let lines = [
                String::new(),
                "Installing the update.".into(),
                "Keep the reader charged or plugged in.".into(),
                "When it says Update complete,".into(),
                "tap Restart.".into(),
            ];
            let pixels = reader
                .render_panel(&lines, levels)
                .map_err(|e| e.to_string())?;
            pack_pixels(&pixels, reader.state.rotation, &mut plane)?;
            screen.present_clean(&plane)?;
            let error = update::install();
            log::warn!("Update not started: {error}");
            updater.rescan();
            ui.set_update(Some(updater.view(ui.language())));
            ui.open();
            ui.show_error(error);
            render(&mut reader, &ui, &mut plane)?;
            screen.present(&plane)?;
        }
        if setup.take_storage_request() || storage_command {
            let busy = setup.transferring()
                || updater.is_busy()
                || kosync.as_ref().is_some_and(|sync| sync.is_busy())
                || retiring.is_some();
            match usb::prepare(
                &mut reader,
                &ui,
                &mut screen,
                journal.as_mut(),
                &mut plane,
                busy,
            ) {
                Ok(()) => {
                    // Dropping the reader joins any FB2 worker. The mount
                    // goes last, before the one-shot reboot is armed.
                    drop(setup);
                    drop(ui);
                    drop(reader);
                    drop(journal);
                    drop(screen);
                    if storage_command {
                        console.storage_reply(None);
                    }
                    usb::enter();
                }
                Err(error) => {
                    if storage_command {
                        console.storage_reply(Some(&error));
                    }
                    log::warn!("Storage handoff cancelled: {error}");
                    let light = reader.state.frontlight;
                    let _ = screen.set_light(light.brightness, light.warmth);
                    if !ui.is_open() {
                        ui.open();
                    }
                    ui.show_error(error);
                    render(&mut reader, &ui, &mut plane)?;
                    screen.present(&plane)?;
                }
            }
        }
        attend!(false);
        let manual_sleep = ui.take_sleep_request();
        let idle_now = idle_epoch.elapsed().as_millis().min(u64::MAX as u128) as u64;
        idle.configure(idle_now, reader.state.idle_sleep.minutes() * 60 * 1000);
        let working = setup.transferring()
            || reader.document.indexing_book()
            || ui.is_scanning()
            || ui.is_opening()
            || ui.is_reflowing()
            || ui.is_navigating()
            || ui.is_preview_opening()
            || ui.is_dictionary_opening()
            || network_work!();
        // Deep sleep drops the USB connection, so an attached host keeps the
        // device awake; it is then powered and usually being driven over USB.
        // The idle interval starts again when the host leaves.
        if unhosted.is_some_and(|until| Instant::now() >= until) {
            // The restart keeps the device awake for long enough to answer
            // the host that now finds it attached.
            power_log.line("test on battery over", conditions(&screen, &reader.state));
            if let Some(mut report) = power::modes() {
                report.push_str(&task_shares(&mut window_tasks).join("\n"));
                let _ = std::fs::write("/sdcard/folioink/power-modes.txt", report);
            }
            console::set_attached(true);
            unsafe { esp_idf_svc::sys::esp_restart() }
        }
        let hosted =
            unhosted.is_none() && unsafe { esp_idf_svc::sys::usb_serial_jtag_is_connected() };
        let automatic_sleep = idle.poll(
            idle_now,
            journal.is_some() && !hosted && !stay_awake,
            working,
        );
        // A host loses the device when the processor sleeps, so one that is
        // attached keeps it awake.
        awake.hold(hosted);
        // A host is served promptly; the processor cannot sleep for it anyway.
        // A turn-based scene waits for input like a reading page. The next
        // book page stays pending until the player returns to the reader.
        let prompt_poll = if ui.is_game_open() {
            light_redraw || light_save
        } else {
            preparing || (ui.is_open() && last_input.elapsed() < MENU_ATTENTION)
        };
        quiet = !hosted
            && !working
            && !prompt_poll
            && !dirty
            && carry.is_none()
            // The gray pass is due a moment after the last input.
            && !screen.is_unsettled()
            && retiring.is_none()
            && !ui.is_busy()
            && screen.tailnet.driver().is_none()
            && !cfg!(feature = "bluetooth");
        let wake_after = timed_sleep.take();
        let asked = !setup.transferring()
            && !network_work!()
            && (manual_sleep || wake_after.is_some() || automatic_sleep);
        // When to sleep now, and the checksum of a sleep page already shown.
        let mut sleeping = None::<(Option<Duration>, Option<u32>)>;
        if let Some((wake_after, shown)) = retiring {
            if !network_work!() && !setup.transferring() {
                log::info!("Sync before sleep: finished");
                retiring = None;
                sleeping = Some((wake_after, Some(shown)));
            }
        } else if asked {
            idle.suppress_until_activity();
            // The position goes to the sync server first, behind the sleep
            // page, so that sleeping looks immediate.
            let unsent = reader.state.sync_automatically
                && can_sync
                && journal.is_some()
                && kosync
                    .as_ref()
                    .is_some_and(|sync| !sync.is_busy() && sync.has_unsent(&reader));
            let shown = unsent
                .then(|| -> Result<u32, String> {
                    power::wait_for_release()?;
                    ui.release_dictionary();
                    let levels = if cfg!(feature = "grayscale") { 4 } else { 2 };
                    let pixels = ui
                        .render_sleep(&mut reader, levels)
                        .map_err(|e| format!("Sleep screen failed: {e}"))?;
                    pack_pixels(&pixels, reader.state.rotation, &mut plane)?;
                    screen.present_clean(&plane)?;
                    Ok(folioink_picco_board::console::crc32(0, &plane))
                })
                .and_then(Result::ok)
                .filter(|_| {
                    (!sync_tailnet || screen.tailnet.ensure().is_ok())
                        && kosync
                            .as_mut()
                            .is_some_and(|sync| sync.reconcile(&reader, sync_transport!(), true))
                });
            match shown {
                Some(shown) => {
                    log::info!("Sync before sleep: started");
                    retiring = Some((wake_after, shown));
                    attend!(false);
                }
                None => sleeping = Some((wake_after, None)),
            }
        }
        if let Some((wake_after, shown)) = sleeping {
            // Written while the card is still mounted.
            power_log.line("sleep", conditions(&screen, &reader.state));
            let prepared = (|| -> Result<(), String> {
                power::wait_for_release()?;
                if kosync
                    .as_mut()
                    .is_some_and(|sync| !sync.cancel_and_wait(Duration::from_secs(5)))
                {
                    return Err("KOReader request is still stopping".into());
                }
                let store = journal
                    .as_mut()
                    .ok_or_else(|| "Sleep requires a writable state journal".to_string())?;
                record_book_position(&mut reader);
                store
                    .save(&reader.state)
                    .map_err(|e| format!("Sleep save failed: {e}"))?;
                ui.release_dictionary();
                let levels = if cfg!(feature = "grayscale") { 4 } else { 2 };
                let pixels = ui
                    .render_sleep(&mut reader, levels)
                    .map_err(|e| format!("Sleep screen failed: {e}"))?;
                pack_pixels(&pixels, reader.state.rotation, &mut plane)?;
                // Unless it is what the panel already shows.
                if shown != Some(folioink_picco_board::console::crc32(0, &plane)) {
                    screen.present_clean(&plane)?;
                }
                screen.prepare_sleep()
            })();
            match prepared {
                Ok(()) => {
                    drop(ui);
                    drop(reader);
                    drop(journal);
                    drop(screen);
                    power::enter(wake_after);
                }
                Err(error) => {
                    log::warn!("{error}");
                    let light = reader.state.frontlight;
                    if let Err(restore) = screen.set_light(light.brightness, light.warmth) {
                        log::warn!("Light restore failed: {restore}");
                    }
                    ui.open();
                    ui.show_error(error);
                    render(&mut reader, &ui, &mut plane)?;
                    screen.present(&plane)?;
                }
            }
        }
        if power_log.due() {
            power_log.line("awake", conditions(&screen, &reader.state));
        }
        if heap_report.elapsed() >= Duration::from_secs(10) {
            report_heap("running");
            log::info!("battery: {:?}", screen.battery());
            heap_report = Instant::now();
        }
    }
}

const FONTS: &str = "/sdcard/folioink/fonts";

/// The chosen card family, or the card's own `regular.ttf` family, over the
/// embedded family, with the card's fallback faces.
fn load_fonts(card: bool, family: Option<&str>) -> Result<Fonts, String> {
    // The default Russian reading face is independent of the menu typeface.
    #[cfg(feature = "russian")]
    let default_fonts = || {
        Font::from_static(include_bytes!("../../../tests/fixtures/DejaVuSerif.ttf")).map(Fonts::new)
    };
    // Libron, embedded unmodified under the SIL Open Font License; see fonts/.
    #[cfg(not(feature = "russian"))]
    let default_fonts = || -> folioink_reader::Result<Fonts> {
        let face = Font::from_static;
        let mut fonts = Fonts::new(face(include_bytes!("../fonts/Libron-Regular.ttf"))?);
        fonts.bold = Some(face(include_bytes!("../fonts/Libron-Bold.ttf"))?);
        fonts.italic = Some(face(include_bytes!("../fonts/Libron-Italic.ttf"))?);
        fonts.bold_italic = Some(face(include_bytes!("../fonts/Libron-BoldItalic.ttf"))?);
        Ok(fonts)
    };
    if !card {
        return default_fonts()
            .and_then(Fonts::with_cyrillic_fallback)
            .map_err(|e| e.to_string());
    }
    let loaded = folioink_reader::fontset::load(
        std::path::Path::new(FONTS),
        family,
        default_fonts,
        4 * 1024 * 1024,
    )
    .map_err(|e| e.to_string())?;
    for warning in &loaded.warnings {
        log::warn!("Font: {warning}");
    }
    log::info!("Loaded {} bytes of SD font data", loaded.bytes);
    loaded
        .fonts
        .with_cyrillic_fallback()
        .map_err(|e| e.to_string())
}

fn startup_reader(
    screen: &mut panel::Screen,
    fonts: Fonts,
    state: ReaderState,
    candidates: Vec<(std::path::PathBuf, bool)>,
    index_store: Option<folioink_reader::page_index::IndexStore>,
) -> Result<(Reader, bool), String> {
    let specimen = || {
        Document::from_text(
            "FolioInk reader specimen",
            include_str!("../../../tests/fixtures/device-reader.txt"),
        )
    };
    let (rotation, inverted) = (state.rotation, state.inverted);
    let mut startup =
        ReaderStartup::from_document(specimen().map_err(|e| e.to_string())?, fonts, state)
            .map_err(|e| e.to_string())?;
    startup.set_index_store(index_store.clone());
    let levels = if cfg!(feature = "grayscale") { 4 } else { 2 };
    let mut plane =
        vec![255; folioink_picco_board::PLANE_BYTES * if cfg!(feature = "grayscale") { 2 } else { 1 }];
    'books: for (path, resumed) in candidates {
        if let Err(error) = std::fs::write(OPENING_MARKER, path.as_os_str().as_encoded_bytes()) {
            log::warn!("Cannot mark {} as opening: {error}", path.display());
        }
        if let Err(error) = startup.open_cached_file(&path, "/sdcard/folioink", LIBRARY_LIMIT) {
            log::warn!("Cannot open {}: {error}", path.display());
            continue;
        }
        let mut pixels = startup.loading_frame(levels).map_err(|e| e.to_string())?;
        if inverted {
            folioink_reader::display::invert(&mut pixels);
        }
        pack_pixels(&pixels, rotation, &mut plane)?;
        drop(pixels);
        screen.present_oriented(&plane, orientation(rotation))?;
        loop {
            std::thread::sleep(Duration::from_millis(10));
            screen.poll_wifi();
            if screen.event().is_some() {
                log::info!("Startup opening cancelled");
                break 'books;
            }
            let stepped = Instant::now();
            let step = threads::book_step(|| startup.step_for(Duration::from_millis(5)));
            if stepped.elapsed() >= Duration::from_millis(250) {
                log::info!(
                    "Startup step took {} ms; {} pages indexed",
                    stepped.elapsed().as_millis(),
                    startup.indexed_pages()
                );
                report_heap("startup");
            }
            match step {
                Ok(true) => {
                    return startup
                        .finish()
                        .map(|reader| (reader, resumed))
                        .map_err(|e| e.to_string());
                }
                Ok(false) => {}
                Err(error) => {
                    log::warn!("Cannot load {}: {error}", path.display());
                    continue 'books;
                }
            }
        }
    }
    let (fonts, state) = startup.cancel();
    let mut fallback =
        ReaderStartup::from_document(specimen().map_err(|e| e.to_string())?, fonts, state)
            .map_err(|e| e.to_string())?;
    loop {
        std::thread::sleep(Duration::from_millis(10));
        screen.poll_wifi();
        let _ = screen.event();
        if fallback.step().map_err(|e| e.to_string())? {
            return fallback
                .finish()
                .map(|mut reader| {
                    reader.set_index_store(index_store);
                    (reader, false)
                })
                .map_err(|e| e.to_string());
        }
    }
}

fn render(reader: &mut Reader, ui: &ReaderUi, plane: &mut [u8]) -> Result<(), String> {
    let pixels = ui
        .render(reader, if cfg!(feature = "grayscale") { 4 } else { 2 })
        .map_err(|e| e.to_string())?;
    pack_pixels(&pixels, reader.state.rotation, plane)
}

fn pack_pixels(
    pixels: &[u8],
    rotation: folioink_reader::state::Rotation,
    plane: &mut [u8],
) -> Result<(), String> {
    if cfg!(feature = "grayscale") {
        let (msb, lsb) = plane.split_at_mut(folioink_picco_board::PLANE_BYTES);
        orientation(rotation)
            .grayscale(pixels, msb, lsb)
            .map_err(|e| format!("{e:?}"))
    } else {
        orientation(rotation)
            .monochrome(pixels, plane)
            .map_err(|e| format!("{e:?}"))
    }
}

fn wifi_label(label: &'static str, lang: Language) -> &'static str {
    match label {
        "Wi-Fi AP" => lang.tr3("Точка Wi-Fi", label, "Wi-Fi нүктесі"),
        "Wi-Fi off" => lang.tr3("Wi-Fi выкл.", label, "Wi-Fi өшірулі"),
        "Wi-Fi idle" => lang.tr3("Wi-Fi спит", label, "Wi-Fi ұйқыда"),
        "Wi-Fi online, time?" => lang.tr3("Wi-Fi без времени", label, "Wi-Fi уақытсыз"),
        "Wi-Fi retry" => lang.tr3("Wi-Fi повтор", label, "Wi-Fi қайталау"),
        "Wi-Fi connecting" => lang.tr3("Wi-Fi поиск", label, "Wi-Fi іздеу"),
        "Wi-Fi online" => lang.tr3("Wi-Fi в сети", label, "Wi-Fi қосылды"),
        "Wi-Fi stopped" => lang.tr3("Wi-Fi остановлен", label, "Wi-Fi тоқтады"),
        _ => label,
    }
}

fn battery_label(sample: Option<folioink_picco_board::battery::Sample>, lang: Language) -> String {
    use folioink_picco_board::battery::Power;
    let Some(sample) = sample else {
        return lang
            .tr3(
                "Нет данных о заряде",
                "Battery unavailable",
                "Батарея деректері жоқ",
            )
            .into();
    };
    let voltage = sample
        .millivolts
        .map(|mv| format!("{mv}mV"))
        .unwrap_or_else(|| lang.tr3("мВ?", "voltage?", "кернеу?").into());
    let percentage = sample
        .percentage
        .map(|p| format!("~{p}%"))
        .unwrap_or_else(|| "?%".into());
    let power = match sample.power {
        None => lang.tr3("питание?", "power?", "қуат?"),
        Some(Power::Battery) => lang.tr3("батарея", "battery", "батарея"),
        Some(Power::Charging) => lang.tr3("зарядка", "charging", "қуатталуда"),
        Some(Power::Complete) => lang.tr3("заряжено", "complete", "толды"),
        Some(Power::External) => lang.tr3("от сети", "external", "сыртқы қуат"),
    };
    format!(
        "{} {percentage} {voltage} {power}",
        lang.tr3("Заряд", "Battery", "Батарея")
    )
}

fn orientation(
    rotation: folioink_reader::state::Rotation,
) -> folioink_picco_board::orientation::Orientation {
    use folioink_picco_board::orientation::Orientation;
    match rotation {
        folioink_reader::state::Rotation::Portrait => Orientation::Portrait,
        folioink_reader::state::Rotation::Clockwise => Orientation::Clockwise,
        folioink_reader::state::Rotation::Inverted => Orientation::Inverted,
        folioink_reader::state::Rotation::Counterclockwise => Orientation::Counterclockwise,
    }
}

/// What the power record notes beside the battery.
fn conditions(screen: &panel::Screen, state: &ReaderState) -> crash::Conditions {
    crash::Conditions {
        battery: screen.battery(),
        frontlight: state.frontlight.brightness,
        wifi: screen.wifi_label(),
    }
}

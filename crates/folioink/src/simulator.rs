#[cfg(all(unix, not(target_os = "espidf")))]
mod host_trust;
#[cfg(all(unix, not(target_os = "espidf")))]
mod state_file;

#[cfg(unix)]
#[path = "../../../firmware/picco/src/catalog.rs"]
mod catalog_menu;
#[cfg(unix)]
mod host_http;
#[cfg(unix)]
mod simulator_tailnet;
#[cfg(unix)]
mod network {
    pub struct Transport;
    impl folioink_catalog::http::Transport for Transport {
        fn connect(
            &mut self,
            url: &url::Url,
            deadline: folioink_catalog::deadline::Limit,
            cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
        ) -> std::io::Result<Box<dyn folioink_catalog::http::Stream>> {
            folioink_catalog::http::Transport::connect(
                &mut super::host_http::HostTransport { endpoint: None },
                url,
                deadline,
                cancelled,
            )
        }
    }
}

use anyhow::Result;
use clap::Parser;
use folioink_picco_board::{
    input::Turn,
    touch::{self, Gesture},
};
use folioink_reader::{
    controller::{Action, Effect, Reader, ReaderStartup},
    layout::{Font, Fonts},
    state::{Library, ReaderState},
    ui::{Language, ReaderUi},
};
use minifb::{InputCallback, Key, MouseButton, MouseMode, Window, WindowOptions};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq)]
enum InputEvent {
    Key(Key),
    Text(char),
}

#[derive(Default)]
struct KeyEvents {
    pressed: VecDeque<InputEvent>,
    held: Vec<Key>,
}

impl KeyEvents {
    fn push(&mut self, event: InputEvent) {
        if self.pressed.len() == 64 {
            self.pressed.pop_front();
        }
        self.pressed.push_back(event);
    }
}
struct Keyboard(Rc<RefCell<KeyEvents>>);
impl InputCallback for Keyboard {
    fn add_char(&mut self, value: u32) {
        if let Some(character) = char::from_u32(value) {
            self.0.borrow_mut().push(InputEvent::Text(character));
        }
    }
    fn set_key_state(&mut self, key: Key, down: bool) {
        let mut events = self.0.borrow_mut();
        if down && !events.held.contains(&key) {
            events.held.push(key);
            events.push(InputEvent::Key(key));
        } else if !down {
            events.held.retain(|held| *held != key);
        }
    }
}
use std::{
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct Mouse {
    down: bool,
    start: Option<((u16, u16), Instant)>,
    moved: bool,
}

impl Mouse {
    // Wait for release so a drag never taps its starting point. Once the
    // pointer leaves the window, ignore this press even if it comes back.
    fn sample(
        &mut self,
        down: bool,
        point: Option<(u16, u16)>,
        size: (usize, usize),
        now: Instant,
    ) -> Option<Gesture> {
        let was_down = std::mem::replace(&mut self.down, down);
        let Some(point) = point else {
            self.start = None;
            return None;
        };
        if down && !was_down {
            self.start = Some((point, now));
            self.moved = false;
            return None;
        }
        let (from, started) = self.start?;
        self.moved |= from.0.abs_diff(point.0) > touch::TAP_SLOP
            || from.1.abs_diff(point.1) > touch::TAP_SLOP;
        let elapsed = now.duration_since(started).as_millis() as u64;
        if down {
            if !self.moved && elapsed >= touch::HOLD_MS {
                self.start = None;
                return Some(Gesture::Hold {
                    x: from.0,
                    y: from.1,
                });
            }
            return None;
        }
        self.start = None;
        // A normal mouse click can be shorter than the touch debounce time.
        if !self.moved {
            return Some(Gesture::Tap {
                x: from.0,
                y: from.1,
            });
        }
        if !touch::CONTACT_MS.contains(&elapsed) {
            return None;
        }
        touch::classify_swipe(size.0, size.1, from, point)
    }
}

#[derive(Parser)]
#[command(about = "FolioInk native e-paper reader simulator")]
struct Args {
    #[arg(required_unless_present = "games")]
    book: Option<PathBuf>,
    /// Offline StarDict .ifo file for selection lookup.
    #[arg(long)]
    dictionary: Option<PathBuf>,
    /// Directory of StarDict .ifo files for the dictionary chooser.
    #[arg(long, conflicts_with = "dictionary")]
    dictionary_directory: Option<PathBuf>,
    /// Directory for downloads and optional catalog.url, catalog.urls and catalog-auth.json.
    #[cfg(unix)]
    #[arg(long)]
    catalog_directory: Option<PathBuf>,
    /// Private KOReader account and server configuration.
    #[cfg(unix)]
    #[arg(long)]
    kosync_config: Option<PathBuf>,
    /// Directory containing private tailnet.json and the host identity subdirectory.
    #[cfg(unix)]
    #[arg(long, requires = "tailnet_endpoint")]
    tailnet_directory: Option<PathBuf>,
    /// Numeric coordinator address; TLS verifies the host in tailnet.json.
    #[cfg(unix)]
    #[arg(long, requires = "tailnet_directory")]
    tailnet_endpoint: Option<std::net::SocketAddr>,
    /// Explicit DER CA for the coordinator only; replaces Mozilla roots for this connection.
    #[cfg(unix)]
    #[arg(long, requires = "tailnet_directory")]
    tailnet_ca: Option<PathBuf>,
    /// Explicit DER CA for authorized relays, separate from coordinator and service trust.
    #[cfg(unix)]
    #[arg(long, requires = "tailnet_directory")]
    tailnet_relay_ca: Option<PathBuf>,
    /// Use DERP only; disable direct UDP, discovery probes and STUN.
    #[cfg(unix)]
    #[arg(long, requires = "tailnet_directory")]
    tailnet_relay_only: bool,
    /// Explicit DER CA for tailnet catalog/sync HTTPS; does not change LAN or control trust.
    #[cfg(unix)]
    #[arg(long, requires = "tailnet_directory")]
    tailnet_service_ca: Option<PathBuf>,
    /// Book library root. The Games menu looks in its games/ subdirectory.
    #[arg(long)]
    library: Option<PathBuf>,
    /// Show the home screen at startup, keeping the current reading position.
    #[arg(long)]
    home: bool,
    /// Open the game shelf directly. A book is optional in this mode.
    #[arg(long, requires = "library", conflicts_with = "home")]
    games: bool,
    #[arg(long)]
    font: PathBuf,
    #[arg(long)]
    fallback_font: Vec<PathBuf>,
    #[arg(
        long,
        default_value = "output/simulator.json",
        default_value_if("games", "true", "output/simulator-games.json")
    )]
    state: PathBuf,
    /// Use separate numbered state and page indexes when the requested state is busy.
    #[cfg(all(unix, not(target_os = "espidf")))]
    #[arg(long)]
    separate_state_if_busy: bool,
    /// Override the reader UI and keyboard language for this launch (en, ru or kk).
    #[arg(long, value_parser = language)]
    language: Option<Language>,
    /// First-run language when Settings has no saved choice (en, ru or kk).
    #[arg(long, default_value = "en", value_parser = language)]
    default_language: Language,
    #[arg(long, default_value_t = 4, value_parser = levels)]
    levels: u16,
}
fn language(value: &str) -> Result<Language, String> {
    match value {
        "en" => Ok(Language::English),
        "ru" => Ok(Language::Russian),
        "kk" => Ok(Language::Kazakh),
        _ => Err("language must be en, ru or kk".into()),
    }
}

fn levels(value: &str) -> Result<u16, String> {
    match value.parse() {
        Ok(value @ (2 | 4 | 256)) => Ok(value),
        _ => Err("levels must be 2, 4, or 256".into()),
    }
}

fn save(reader: &mut Reader, path: &PathBuf) -> Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let access = reader
        .state
        .books
        .get(&reader.document.metadata.id)
        .filter(|book| book.position == reader.position())
        .map_or(now, |book| book.last_opened);
    reader.record_position(access);
    reader.state.save(path)?;
    Ok(())
}

/// Identifies this build to the page index store, whose records hold only for
/// the layout code that made them. The Picco uses its image hash; the path,
/// size and modification time of the running executable stand in for one
/// here, and differ after every rebuild.
fn build_salt() -> Result<String> {
    let path = std::env::current_exe()?;
    let file = std::fs::metadata(&path)?;
    let modified = file.modified()?.duration_since(UNIX_EPOCH)?;
    Ok(format!(
        "{}:{}:{}",
        path.display(),
        file.len(),
        modified.as_nanos()
    ))
}

#[cfg(all(unix, not(target_os = "espidf")))]
fn simulator_state(
    path: &std::path::Path,
    separate_if_busy: bool,
) -> Result<state_file::StateFile> {
    use state_file::StateFile;
    if !separate_if_busy {
        return StateFile::acquire(path);
    }
    if let Some(state) = StateFile::try_acquire(path)? {
        return Ok(state);
    }
    let stem = path
        .file_stem()
        .ok_or_else(|| anyhow::anyhow!("missing state filename"))?;
    for number in 2..=u32::MAX {
        let mut name = stem.to_os_string();
        name.push(format!("-{number}"));
        if let Some(extension) = path.extension() {
            name.push(".");
            name.push(extension);
        }
        if let Some(state) = StateFile::try_acquire(&path.with_file_name(name))? {
            return Ok(state);
        }
    }
    anyhow::bail!("no free simulator state file")
}

fn main() -> Result<()> {
    let args = Args::parse();
    #[cfg(all(unix, not(target_os = "espidf")))]
    let state_file = simulator_state(&args.state, args.separate_state_if_busy)?;
    #[cfg(all(unix, not(target_os = "espidf")))]
    let state = ReaderState::load(state_file.path())?;
    #[cfg(not(all(unix, not(target_os = "espidf"))))]
    let state = ReaderState::load(&args.state)?;
    let language = args
        .language
        .or(state.ui_language)
        .unwrap_or(args.default_language);
    let ru = language == Language::Russian;
    let kk = language == Language::Kazakh;
    #[cfg(all(unix, not(target_os = "espidf")))]
    if state_file.path().file_name() != args.state.file_name() {
        let message = if kk {
            "Күй файлы бос емес. Бұл терезе оқу орнын бөлек сақтайды"
        } else if ru {
            "Файл состояния занят. Это окно сохраняет прогресс отдельно"
        } else {
            "State file in use. This window saves progress separately"
        };
        eprintln!("{message}: {}", state_file.path().display());
    }
    #[cfg(all(unix, not(target_os = "espidf")))]
    let args = Args {
        state: state_file.path().to_owned(),
        ..args
    };
    let mut fonts = Fonts::new(Font::load(args.font)?);
    fonts.fallback = args
        .fallback_font
        .into_iter()
        .map(Font::load)
        .collect::<folioink_reader::Result<_>>()?;
    state.layout.validate()?;
    let width = state.layout.width as usize;
    let height = state.layout.height as usize;
    let mut window = Window::new(
        if kk {
            "FolioInk - Кітап ашылуда"
        } else if ru {
            "FolioInk - Открытие книги"
        } else {
            "FolioInk - Opening book"
        },
        width,
        height,
        WindowOptions::default(),
    )?;
    let keyboard = Rc::new(RefCell::new(KeyEvents::default()));
    window.set_input_callback(Box::new(Keyboard(keyboard.clone())));
    window.set_target_fps(30);
    let loading = vec![0x00ff_ffff; width * height];
    window.update_with_buffer(&loading, width, height)?;
    let games_root = args.library.clone();
    #[cfg(unix)]
    let library_directory = args.library.or_else(|| args.catalog_directory.clone());
    #[cfg(not(unix))]
    let library_directory = args.library;
    #[cfg(unix)]
    if let (Some(directory), Some(library)) = (&args.catalog_directory, &library_directory) {
        anyhow::ensure!(
            directory
                .canonicalize()?
                .starts_with(library.canonicalize()?),
            "catalog directory must be within the library directory"
        );
    }
    let cached_root = library_directory.as_ref().filter(|directory| {
        args.book
            .as_ref()
            .and_then(|path| path.canonicalize().ok())
            .zip(directory.canonicalize().ok())
            .is_some_and(|(book, root)| book.starts_with(root))
    });
    let mut startup = match (args.book, cached_root) {
        (Some(book), Some(root)) => {
            ReaderStartup::from_cached_file(book, root, 4096, fonts, state)?
        }
        (Some(book), None) => ReaderStartup::from_file(book, fonts, state)?,
        (None, _) => {
            let text = if kk {
                "Түптеме\n\nШытырман оқиғаға оралу үшін басты беттен «Ойындар» бөлімін ашыңыз.\n\nСағат белгісі жүрісті қажет ететін әрекеттерді көрсетеді. Картаны, күнделікті және сөмкені кез келген уақытта ашуға болады."
            } else if ru {
                "Переплёт\n\nЧтобы вернуться к приключениям, откройте раздел «Игры» на главной.\n\nЗначок часов отмечает действия, которые занимают ход. Открывайте карту, журнал и сумку в любое время."
            } else {
                "Adventures\n\nChoose Games on the home screen to return.\n\nActions marked with a clock take a turn. Browsing the map, journal and bag is free."
            };
            let welcome = folioink_reader::document::Document::from_text("FolioInk", text)?;
            ReaderStartup::from_document(welcome, fonts, state)?
        }
    };
    // Load saved page boundaries before laying out the resumed position.
    startup.set_index_store(build_salt().ok().map(|salt| {
        folioink_reader::page_index::IndexStore::new(args.state.with_extension("index"), &salt)
    }));
    loop {
        let cancelled = keyboard
            .borrow_mut()
            .pressed
            .drain(..)
            .any(|event| event == InputEvent::Key(Key::Escape));
        if !window.is_open() || cancelled || window.is_key_down(Key::Escape) {
            return Ok(());
        }
        if startup.step_for(std::time::Duration::from_millis(5))? {
            break;
        }
        let pages = startup.indexed_pages();
        let title = if kk {
            format!("FolioInk - Кітап ашылуда - Өңделген бет саны: {pages} - Esc: тоқтату")
        } else if ru {
            format!("FolioInk - Открытие книги - Обработано страниц: {pages} - Esc: отмена")
        } else {
            format!("FolioInk - Opening book - {pages} pages indexed - Esc: cancel")
        };
        window.set_title(&title);
        window.update();
    }
    let mut reader = startup.finish()?;
    reader.record_position(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
    drop(loading);
    let mut ui = ReaderUi::default();
    ui.set_language(language);
    // Only an explicit --library opts into game files and save slots.
    if let Some(root) = games_root {
        ui.configure_games(root);
    }
    if let Some(directory) = args.dictionary_directory {
        ui.configure_dictionaries(
            folioink_reader::dictionary::discover(directory)?,
            reader.state.dictionary_name.as_deref(),
        )?;
    } else {
        ui.set_dictionary_path(args.dictionary);
    }
    #[cfg(unix)]
    let mut tailnet_manager =
        args.tailnet_directory
            .zip(args.tailnet_endpoint)
            .map(|(directory, endpoint)| {
                simulator_tailnet::Manager::new(directory, endpoint, args.tailnet_ca)
                    .with_relay_options(args.tailnet_relay_ca, args.tailnet_relay_only)
                    .with_service_ca(args.tailnet_service_ca)
            });
    #[cfg(unix)]
    ui.set_tailnet_available(tailnet_manager.is_some());
    #[cfg(unix)]
    let mut kosync = args
        .kosync_config
        .as_deref()
        .map(folioink_kosync::config::Settings::load)
        .transpose()?
        .map(folioink_kosync::session::Session::new);
    #[cfg(unix)]
    ui.set_kosync_available(kosync.is_some());
    #[cfg(unix)]
    let tailnet = folioink_catalog::tailnet::Factory::default();
    #[cfg(unix)]
    let mut catalog = Some(if let Some(path) = args.catalog_directory.as_deref() {
        catalog_menu::CatalogMenu::load_from(path)
            .map_err(anyhow::Error::msg)?
            .unwrap_or_else(|| catalog_menu::CatalogMenu::presets(path.to_owned()))
    } else {
        // Do not implicitly read a catalog authorization file next to an
        // arbitrary book. Only --catalog-directory opts into credentials.
        let directory = library_directory.clone().unwrap_or_else(|| {
            args.state
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."))
                .to_owned()
        });
        catalog_menu::CatalogMenu::presets(directory)
    });
    #[cfg(unix)]
    let mut catalog_jobs = catalog_menu::Jobs::default();
    #[cfg(unix)]
    if let Some(catalog) = &mut catalog {
        catalog.set_foliowake_state(&args.state);
        catalog.set_transport_factory(std::sync::Arc::new(move |origins| {
            tailnet.routed(host_http::HostTransport { endpoint: None }, origins)
        }));
        ui.set_catalog_available(true);
    }
    let library = library_directory
        .as_ref()
        .map(|directory| Library::load_cached(directory, 4096))
        .transpose()?
        .unwrap_or_default();
    ui.set_library(library);
    let mut initial_scan = None;
    if let Some(directory) = library_directory {
        match folioink_reader::state::LibraryScan::refresh(&directory, 4096) {
            Ok(scan) => initial_scan = Some(scan),
            Err(error) => eprintln!("Library scan unavailable: {error}"),
        }
        ui.configure_library_scan(directory, 4096)?;
    }
    if args.games {
        ui.choose(&mut reader, language.tr3("Игры", "Games", "Ойындар"))?;
    } else if args.home {
        ui.open();
    }
    window.set_target_fps(30);
    let mut pixels = Vec::new();
    let mut dirty = true;
    let mut mouse = Mouse::default();
    let mut error = None::<String>;
    let mut busy = false;
    while window.is_open() {
        if dirty {
            let frame = ui.render(&mut reader, args.levels)?;
            pixels = frame.into_iter().map(|v| u32::from(v) * 0x010101).collect();
            window.set_title(&window_title(&reader, &ui, ui.language(), error.as_deref()));
            dirty = false;
        }
        window.update_with_buffer(&pixels, width, height)?;
        let keys: Vec<_> = keyboard.borrow_mut().pressed.drain(..).collect();
        if !keys.is_empty() {
            mouse.start = None;
        }
        for event in keys {
            if event == InputEvent::Key(Key::Q) && !ui.is_editing() {
                save(&mut reader, &args.state)?;
                return Ok(());
            }
            let result = match event {
                InputEvent::Key(key) => handle_key(&mut reader, &mut ui, key),
                InputEvent::Text(character) => Ok(ui.type_char(character)),
            };
            apply_result(
                result,
                &mut reader,
                &mut ui,
                &args.state,
                &mut dirty,
                &mut error,
            )?;
        }
        let down = window.get_mouse_down(MouseButton::Left);
        let point = window
            .get_mouse_pos(MouseMode::Discard)
            .filter(|_| window.is_active())
            .map(|(x, y)| (x as u16, y as u16));
        if let Some(event) = mouse.sample(down, point, (width, height), Instant::now()) {
            use folioink_reader::ui::Gesture::{Hold, SwipeDown, SwipeUp};
            let result = match event {
                Gesture::Home => ui.home(&mut reader),
                Gesture::Back => ui.edge_back(&mut reader),
                Gesture::Brightness(steps) => ui.adjust_brightness(&mut reader, steps),
                Gesture::Warmth(steps) => ui.adjust_warmth(&mut reader, steps),
                Gesture::Tap { x, y } => ui.tap(&mut reader, x.into(), y.into()),
                Gesture::Swipe(turn) => ui.swipe(&mut reader, turn == Turn::Next),
                Gesture::Slide { up } => {
                    ui.gesture(&mut reader, if up { SwipeUp } else { SwipeDown })
                }
                Gesture::Hold { .. } => ui.gesture(&mut reader, Hold),
            };
            apply_result(
                result,
                &mut reader,
                &mut ui,
                &args.state,
                &mut dirty,
                &mut error,
            )?;
        }
        #[cfg(unix)]
        if let Some(manager) = &mut tailnet_manager {
            if let Some(event) = ui.take_tailnet_event() {
                manager.event(event, &mut ui);
                dirty = true;
            }
            dirty |= manager.poll(&mut ui);
        }
        #[cfg(unix)]
        if let Some(sync) = &mut kosync {
            if let Some(event) = ui.take_kosync_event() {
                let factory = tailnet_manager
                    .as_ref()
                    .map(|manager| manager.factory())
                    .unwrap_or_default();
                let transport = std::sync::Arc::new(move |origins: &[String]| {
                    factory.routed(host_http::HostTransport { endpoint: None }, origins)
                });
                if let Err(message) = sync.event(event, &reader, &mut ui, transport) {
                    ui.show_error(message);
                }
                dirty = true;
            }
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
            dirty |= sync.poll(&mut reader, &mut ui, now, |state| state.save(&args.state));
        }
        #[cfg(unix)]
        if let Some(catalog) = &mut catalog {
            if let Some(event) = ui.take_catalog_event() {
                let factory = tailnet_manager
                    .as_ref()
                    .map(|manager| manager.factory())
                    .unwrap_or_default();
                catalog.set_transport_factory(std::sync::Arc::new(move |origins| {
                    factory.routed(host_http::HostTransport { endpoint: None }, origins)
                }));
                if let Err(message) = catalog.event(event, &mut catalog_jobs, &mut ui) {
                    ui.show_error(message);
                }
                dirty = true;
            }
            let items = ui.menu_items(&reader);
            if catalog.poll(&mut catalog_jobs, &mut ui, items) {
                dirty = true;
            }
        }
        match ui.poll_initial_library(&reader, &mut initial_scan) {
            Ok(Effect::Redraw) => dirty = true,
            Ok(_) => {}
            Err(error) => {
                initial_scan = None;
                eprintln!("Library scan interrupted: {error}");
            }
        }
        if ui.poll_scan() == Effect::Redraw {
            dirty = true;
        }
        if ui.poll_dictionary(&mut reader) == Effect::Redraw {
            dirty = true;
        }
        if ui.poll_preview(&mut reader) == Effect::Redraw {
            dirty = true;
        }
        if ui.poll_navigation(&mut reader) == Effect::Redraw {
            dirty = true;
            save(&mut reader, &args.state)?;
        }
        if ui.poll_reflow(&mut reader) == Effect::Redraw {
            dirty = true;
            save(&mut reader, &args.state)?;
        }
        if ui.poll_open(&mut reader) == Effect::Redraw {
            dirty = true;
            save(&mut reader, &args.state)?;
        }
        // Index the rest of the chapter and the next one between inputs.
        if !ui.is_busy() {
            if let Err(error) = reader.poll_book_index() {
                ui.open();
                ui.show_error(error.to_string());
                dirty = true;
            }
            if !ui.is_game_open() {
                reader.index_step()?;
            }
        }
        // The busy mark appears and disappears with pending work.
        if ui.is_busy() != busy {
            busy = !busy;
            dirty = true;
        }
    }
    save(&mut reader, &args.state)
}

fn window_title(reader: &Reader, ui: &ReaderUi, language: Language, error: Option<&str>) -> String {
    let label = |en: &'static str, ru: &'static str, kk: &'static str| language.tr3(ru, en, kk);
    let title = if let Some(message) = error.or_else(|| ui.error_message()) {
        message.to_owned()
    } else if ui.is_game_open() {
        label(
            "Games — Enter to choose, Esc to go back",
            "Игры — Enter для выбора, Esc для возврата",
            "Ойындар — Enter таңдайды, Esc артқа қайтарады",
        )
        .into()
    } else if let Some(status) = ui.kosync_status() {
        format!(
            "{} - {status}",
            label(
                "KOReader sync",
                "Синхронизация KOReader",
                "KOReader синхрондауы"
            )
        )
    } else if ui.is_dictionary_result() {
        label(
            "Dictionary - Backspace: selection",
            "Словарь - Backspace: к выделению",
            "Сөздік — Backspace белгілеуге оралады",
        )
        .into()
    } else if ui.is_dictionary_opening() {
        label(
            "Preparing dictionary",
            "Подготовка словаря",
            "Сөздік дайындалуда",
        )
        .into()
    } else if ui.is_footnote_open() {
        label(
            "Footnote — arrows turn pages, Esc closes",
            "Сноска — стрелки листают, Esc закрывает",
            "Түсіндірме — бағыттауыштар беттейді, Esc жабады",
        )
        .into()
    } else if ui.is_preview_opening() {
        label("Opening link preview", "Открытие ссылки", "Сілтеме ашылуда").into()
    } else if let Some((page, count)) = ui.preview_page() {
        match language {
            Language::English => {
                format!("Link preview {page}/{count} - Enter: follow - Backspace: close")
            }
            Language::Kazakh => format!("Сілтеме {page}/{count} - Enter: өту - Backspace: жабу"),
            Language::Russian => {
                format!("Просмотр ссылки {page}/{count} - Enter: перейти - Backspace: закрыть")
            }
        }
    } else if ui.is_editing() && ui.is_catalog_open() {
        label("OPDS catalog", "Каталог OPDS", "OPDS каталогы").into()
    } else if ui.is_editing() {
        label("Library search", "Поиск в библиотеке", "Кітапханадан іздеу").into()
    } else if ui.is_scanning() {
        label("Scanning library", "Поиск книг", "Кітап іздеу").into()
    } else {
        let chapter = reader.position().chapter;
        let chapters = reader.document.metadata.chapters.len();
        let section = match language {
            Language::English => reader.section_label(),
            Language::Kazakh if chapter < chapters => format!("тарау {}/{chapters}", chapter + 1),
            Language::Kazakh => "қосымша".into(),
            Language::Russian if chapter < chapters => format!("глава {}/{chapters}", chapter + 1),
            Language::Russian => "приложение".into(),
        };
        format!(
            "{} - {section} - {} {}/{} - Tab: {}",
            reader.document.metadata.title,
            label("page", "стр.", "бет"),
            reader.page_index() + 1,
            reader.page_count(),
            label("menu", "меню", "мәзір")
        )
    };
    format!("FolioInk - {title}")
}

fn handle_key(reader: &mut Reader, ui: &mut ReaderUi, key: Key) -> folioink_reader::Result<Effect> {
    match key {
        Key::Backspace if ui.is_editing() => Ok(ui.delete_char()),
        Key::Enter if ui.is_editing() => Ok(ui.submit_edit(reader)),
        Key::Space if ui.is_editing() => Ok(Effect::Unchanged),
        Key::Tab | Key::Escape => {
            if ui.is_open() {
                ui.back(reader)
            } else {
                ui.select(reader)
            }
        }
        Key::Backspace => ui.back(reader),
        Key::Enter => ui.select(reader),
        Key::Right | Key::Down | Key::PageDown | Key::Space => ui.turn(reader, true),
        Key::Left | Key::Up | Key::PageUp => ui.turn(reader, false),
        Key::B if !ui.is_open() => reader.dispatch(Action::ToggleBookmark),
        Key::Equal if !ui.is_open() => ui.resize(reader, 2.0),
        Key::Minus if !ui.is_open() => ui.resize(reader, -2.0),
        _ => Ok(Effect::Unchanged),
    }
}

fn apply_result(
    result: folioink_reader::Result<Effect>,
    reader: &mut Reader,
    ui: &mut ReaderUi,
    state: &PathBuf,
    dirty: &mut bool,
    error: &mut Option<String>,
) -> Result<()> {
    match result {
        Ok(effect) => {
            *error = None;
            // The simulator persists the requested level without controlling a lamp.
            let light_changed = ui.take_light_request();
            if effect != Effect::Unchanged {
                *dirty = true;
            }
            // Game turns have their own saves and never advance the book.
            if (light_changed
                || (effect != Effect::Unchanged && !ui.is_game_open() && !ui.is_footnote_open()))
                && !ui.focus_on_saved_page(reader)
            {
                save(reader, state)?;
            }
        }
        Err(cause) => {
            *error = Some(cause.to_string());
            *dirty = true;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(all(unix, not(target_os = "espidf")))]
    #[test]
    fn separate_state_reuses_the_first_free_slot_and_never_unlocks_a_running_reader() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let path = root.join("reader.test.json");
        let first = simulator_state(&path, true).unwrap();
        assert_eq!(first.path(), path);
        assert!(simulator_state(&path, false).is_err());
        let second = simulator_state(&path, true).unwrap();
        let third = simulator_state(&path, true).unwrap();
        assert_eq!(second.path(), root.join("reader.test-2.json"));
        assert_eq!(third.path(), root.join("reader.test-3.json"));
        assert_ne!(
            first.path().with_extension("index"),
            second.path().with_extension("index")
        );
        drop(second);
        let reused = simulator_state(&path, true).unwrap();
        assert_eq!(reused.path(), root.join("reader.test-2.json"));
        drop(first);
        assert_eq!(simulator_state(&path, true).unwrap().path(), path);
    }

    #[cfg(all(unix, not(target_os = "espidf")))]
    #[test]
    fn separate_state_refuses_unsafe_paths_even_in_secondary_slots() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.json");
        let _first = simulator_state(&path, false).unwrap();
        std::os::unix::fs::symlink(&path, directory.path().join("state-2.json")).unwrap();
        assert!(simulator_state(&path, true).is_err());
    }

    #[cfg(all(unix, not(target_os = "espidf")))]
    #[test]
    fn simulator_accepts_russian_and_opt_in_secondary_state() {
        let parse = |extra: &[&str]| {
            Args::try_parse_from(
                ["folioink-simulator", "том 1.fb2.zip", "--font", "font.ttf"]
                    .into_iter()
                    .chain(extra.iter().copied()),
            )
        };
        let defaults = parse(&[]).unwrap();
        assert_eq!(defaults.default_language, Language::English);
        assert_eq!(defaults.language, None);
        assert!(!defaults.separate_state_if_busy);
        assert_eq!(
            parse(&["--language", "kk"]).unwrap().language,
            Some(Language::Kazakh)
        );
        let ru = parse(&["--language", "ru", "--separate-state-if-busy"]).unwrap();
        assert_eq!(ru.language, Some(Language::Russian));
        assert!(ru.separate_state_if_busy);
        let ru = parse(&["--default-language", "ru"]).unwrap();
        assert_eq!(ru.language, None);
        assert_eq!(ru.default_language, Language::Russian);
        assert!(parse(&["--language", "en"]).is_ok());
        assert!(parse(&["--language", "wrong"]).is_err());
    }

    #[test]
    fn games_startup_only_requires_a_library_and_font() {
        use clap::Parser;
        let parse = |extra: &[&str]| {
            super::Args::try_parse_from(
                ["folioink-simulator", "--font", "font.ttf"]
                    .into_iter()
                    .chain(extra.iter().copied()),
            )
        };
        assert!(
            parse(&["--games", "--library", "root"])
                .unwrap()
                .book
                .is_none()
        );
        assert!(parse(&["--games"]).is_err());
        assert!(parse(&["--library", "root"]).is_err());
        assert_eq!(
            parse(&["--games", "--library", "root"]).unwrap().state,
            std::path::Path::new("output/simulator-games.json")
        );
        assert_eq!(
            parse(&["--games", "--library", "root", "--state", "mine.json"])
                .unwrap()
                .state,
            std::path::Path::new("mine.json")
        );
        assert!(parse(&["--games", "--library", "root", "--home"]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn tailnet_arguments_require_directory_and_numeric_endpoint_together() {
        use clap::Parser;
        let parse = |extra: &[&str]| {
            super::Args::try_parse_from(
                ["folioink-simulator", "book.epub", "--font", "font.ttf"]
                    .into_iter()
                    .chain(extra.iter().copied()),
            )
        };
        assert!(parse(&[]).is_ok());
        assert!(parse(&["--tailnet-ca", "/tmp/root.der"]).is_err());
        assert!(parse(&["--tailnet-relay-ca", "/tmp/root.der"]).is_err());
        assert!(parse(&["--tailnet-relay-only"]).is_err());
        assert!(parse(&["--tailnet-service-ca", "/tmp/root.der"]).is_err());
        assert!(parse(&["--tailnet-directory", "/tmp/tailnet"]).is_err());
        assert!(parse(&["--tailnet-endpoint", "127.0.0.1:443"]).is_err());
        assert!(
            parse(&[
                "--tailnet-directory",
                "/tmp/tailnet",
                "--tailnet-endpoint",
                "control.example:443"
            ])
            .is_err()
        );
        assert!(
            parse(&[
                "--tailnet-directory",
                "/tmp/tailnet",
                "--tailnet-endpoint",
                "127.0.0.1:443"
            ])
            .is_ok()
        );
    }
    use super::*;
    use folioink_reader::document::Document;

    #[test]
    fn pointer_waits_for_release_and_distinguishes_edges_from_page_turns() {
        use std::time::Duration;
        let size = (480, 800);
        let t = Instant::now();
        let mut mouse = Mouse::default();
        for (from, to, expected) in [
            ((240, 799), (240, 630), Gesture::Home),
            ((6, 799), (6, 630), Gesture::Home),
            ((0, 420), (150, 420), Gesture::Back),
            ((6, 420), (155, 370), Gesture::Back),
            ((6, 420), (6, 370), Gesture::Warmth(1)),
            ((6, 370), (6, 420), Gesture::Warmth(-1)),
            ((6, 430), (8, 429), Gesture::Tap { x: 6, y: 430 }),
            ((479, 420), (479, 370), Gesture::Brightness(1)),
            ((479, 370), (479, 420), Gesture::Brightness(-1)),
            ((479, 420), (340, 420), Gesture::Swipe(Turn::Next)),
            ((120, 430), (260, 430), Gesture::Swipe(Turn::Previous)),
            ((240, 430), (240, 320), Gesture::Slide { up: true }),
            ((477, 430), (474, 428), Gesture::Tap { x: 477, y: 430 }),
        ] {
            assert_eq!(mouse.sample(true, Some(from), size, t), None);
            let now = t + Duration::from_millis(200);
            assert_eq!(mouse.sample(true, Some(to), size, now), None);
            assert_eq!(mouse.sample(false, Some(to), size, now), Some(expected));
            assert_eq!(mouse.sample(false, Some(to), size, now), None);
        }
    }

    #[test]
    fn interrupted_and_abandoned_drags_do_not_activate_the_control_underneath() {
        use std::time::Duration;
        let t = Instant::now();
        let mut mouse = Mouse::default();
        let mut sample =
            |down, point, ms| mouse.sample(down, point, (480, 800), t + Duration::from_millis(ms));
        let edge = Some((8, 300));
        assert_eq!(sample(true, edge, 0), None);
        assert_eq!(sample(true, None, 100), None);
        assert_eq!(sample(true, edge, 150), None);
        assert_eq!(sample(false, Some((170, 300)), 250), None);
        assert_eq!(sample(true, edge, 300), None);
        assert_eq!(sample(true, Some((90, 300)), 400), None);
        assert_eq!(sample(false, edge, 550), None);
        assert_eq!(sample(true, edge, 600), None);
        assert_eq!(
            sample(true, edge, 1200),
            Some(Gesture::Hold { x: 8, y: 300 })
        );
        assert_eq!(sample(false, edge, 1230), None);
    }

    #[test]
    fn a_one_frame_click_still_works_but_a_timed_out_swipe_is_ignored() {
        use std::time::Duration;
        let t = Instant::now();
        let mut mouse = Mouse::default();
        let size = (480, 800);
        let start = Some((24, 32));
        assert_eq!(mouse.sample(true, start, size, t), None);
        assert_eq!(
            mouse.sample(false, start, size, t + Duration::from_millis(33)),
            Some(Gesture::Tap { x: 24, y: 32 })
        );
        let t = t + Duration::from_millis(100);
        assert_eq!(mouse.sample(true, start, size, t), None);
        assert_eq!(
            mouse.sample(false, Some((160, 32)), size, t + Duration::from_secs(2)),
            None
        );
    }

    fn complete_navigation(reader: &mut Reader, ui: &mut ReaderUi) {
        for _ in 0..16_384 {
            if !ui.is_navigating() {
                return;
            }
            ui.poll_navigation(reader);
        }
        assert!(!ui.is_navigating());
    }

    #[test]
    fn game_keys_and_saves_leave_the_reading_position_alone() {
        let root = tempfile::tempdir().unwrap();
        let games = root.path().join("games");
        std::fs::create_dir(&games).unwrap();
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixtures = manifest.join("../../tests/fixtures");
        std::fs::copy(
            manifest.join("../folioink-rpg/tests/fixtures/Вий.fquest"),
            games.join("story.fquest"),
        )
        .unwrap();
        let mut reader = Reader::new(
            Document::open(fixtures.join("sample.epub")).unwrap(),
            Fonts::new(Font::load(fixtures.join("DejaVuSerif.ttf")).unwrap()),
            ReaderState::default(),
        )
        .unwrap();
        let position = reader.position();
        let mut ui = ReaderUi::default();
        ui.configure_library_scan(root.path().into(), 32).unwrap();
        ui.configure_games(root.path().into());
        ui.open();
        ui.choose(&mut reader, "Games").unwrap();
        assert!(ui.is_game_open());
        assert!(window_title(&reader, &ui, Language::Russian, None).contains("Игры"));
        let book_state = root.path().join("reader.json");
        for key in [Key::Enter, Key::Enter, Key::Down, Key::Enter] {
            let effect = handle_key(&mut reader, &mut ui, key);
            let (mut dirty, mut error) = (false, None);
            apply_result(
                effect,
                &mut reader,
                &mut ui,
                &book_state,
                &mut dirty,
                &mut error,
            )
            .unwrap();
            assert!(dirty && error.is_none(), "{error:?}");
        }
        assert!(root.path().join(".saves").is_dir());
        assert!(!book_state.exists());
        handle_key(&mut reader, &mut ui, Key::Escape).unwrap();
        handle_key(&mut reader, &mut ui, Key::Escape).unwrap();
        assert!(!ui.is_game_open());
        assert_eq!(reader.position(), position);
    }

    #[test]
    fn keyboard_navigation_uses_the_shared_menu_and_back_history() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let mut reader = Reader::new(
            Document::open(fixture.join("sample.epub")).unwrap(),
            Fonts::new(Font::load(fixture.join("DejaVuSerif.ttf")).unwrap()),
            ReaderState::default(),
        )
        .unwrap();
        let mut ui = ReaderUi::default();
        let title = window_title(&reader, &ui, Language::Russian, None);
        assert!(
            title.contains("глава 1/") && title.contains("стр. 1/") && title.ends_with("Tab: меню")
        );
        handle_key(&mut reader, &mut ui, Key::Tab).unwrap();
        assert!(ui.is_open());
        let size = reader.state.layout.font_size;
        assert_eq!(
            handle_key(&mut reader, &mut ui, Key::Equal).unwrap(),
            Effect::Unchanged
        );
        assert_eq!(reader.state.layout.font_size, size);
        ui.choose(&mut reader, "This book").unwrap();
        for key in [Key::Enter, Key::Down, Key::Enter] {
            handle_key(&mut reader, &mut ui, key).unwrap();
        }
        assert!(ui.is_navigating());
        assert_eq!(reader.page().start.chapter, 0);
        handle_key(&mut reader, &mut ui, Key::Escape).unwrap();
        assert!(!ui.is_navigating());
        assert_eq!(reader.page().start.chapter, 0);
        for key in [Key::Down, Key::Enter] {
            handle_key(&mut reader, &mut ui, key).unwrap();
        }
        complete_navigation(&mut reader, &mut ui);
        assert!(!ui.is_open());
        assert_eq!(reader.page().start.chapter, 1);
        handle_key(&mut reader, &mut ui, Key::Backspace).unwrap();
        assert!(ui.is_navigating());
        assert_eq!(reader.page().start.chapter, 1);
        complete_navigation(&mut reader, &mut ui);
        assert_eq!(reader.page().start.chapter, 0);
        ui.tap(&mut reader, 240, 400).unwrap();
        assert!(ui.is_open());
        handle_key(&mut reader, &mut ui, Key::Escape).unwrap();
        assert!(!ui.is_open());
    }

    #[test]
    fn short_key_presses_survive_frame_boundaries_in_order() {
        let events = Rc::new(RefCell::new(KeyEvents::default()));
        let mut callback = Keyboard(events.clone());
        callback.set_key_state(Key::Right, true);
        callback.set_key_state(Key::Right, true);
        callback.set_key_state(Key::Right, false);
        callback.set_key_state(Key::B, true);
        callback.set_key_state(Key::B, false);
        assert_eq!(
            events.borrow().pressed.iter().copied().collect::<Vec<_>>(),
            [InputEvent::Key(Key::Right), InputEvent::Key(Key::B)]
        );
        assert!(events.borrow().held.is_empty());
        for _ in 0..100 {
            callback.set_key_state(Key::Left, true);
            callback.set_key_state(Key::Left, false);
        }
        assert_eq!(events.borrow().pressed.len(), 64);
    }
}

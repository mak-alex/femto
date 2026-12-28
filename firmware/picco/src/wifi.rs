//! Wi-Fi station with networks chosen and remembered on the device.
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::modem::WifiModemPeripheral,
    sys,
    wifi::{
        AuthMethod, ClientConfiguration, Configuration, EspWifi, ScanMethod, config::ScanConfig,
    },
};
use folioink_picco_board::wifi::{
    Action, Credentials, Demand, PowerAction, Retry, Saved, Search, StationPower,
};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};
use zeroize::Zeroize;

/// Internal settings key of the remembered networks.
const SETTING: &str = "wifi";
/// Internal settings key of the access point last joined: its channel, its
/// address, then the name of its network. None is secret.
const LAST: &str = "wifi_last";
const LEGACY_FILE: &str = "/sdcard/folioink/wifi.json";
const MAX_VISIBLE: usize = 16;

// Only the main loop owns the radio. Network workers may run before the
// input that launched them has even returned to the loop to wake Wi-Fi.
const OFF: u8 = 0;
const NO_PROFILE: u8 = 1;
const WAITING: u8 = 2;
const ONLINE: u8 = 3;
const HOTSPOT: u8 = 4;
static LINK: AtomicU8 = AtomicU8::new(OFF);

/// Wait for DHCP on either HTTP or HTTPS, observing cancellation and the
/// same deadline used by the transport. Never override a manual shutdown.
pub fn wait_for_link(budget: &folioink_catalog::deadline::Budget) -> io::Result<()> {
    budget.retry(|| {
        let reason = match LINK.load(Ordering::Acquire) {
            ONLINE => return Ok(()),
            WAITING => return Err(io::ErrorKind::WouldBlock.into()),
            NO_PROFILE => "Choose a Wi-Fi network",
            HOTSPOT => "Finish Wi-Fi transfer first",
            _ => "Wi-Fi is off",
        };
        Err(io::Error::new(io::ErrorKind::NotConnected, reason))
    })
}

pub struct Visible {
    pub ssid: String,
    pub secured: bool,
    pub signal: i8,
}

type Driver = EspWifi<'static>;
type Watch = esp_idf_svc::eventloop::EspSubscription<'static, esp_idf_svc::eventloop::System>;

/// How the radio rests while nothing is in flight: it wakes for one beacon
/// in [`LISTEN_BEACONS`] instead of for each that announces broadcasts.
const DOZING: sys::wifi_ps_type_t = sys::wifi_ps_type_t_WIFI_PS_MAX_MODEM;
/// Beacons are usually 102 ms apart, so this is about a second, for which
/// the access point holds what arrives. Nothing reaches the reader unasked
/// while it rests; work of its own wakes the radio fully first.
const LISTEN_BEACONS: u16 = 10;

pub struct Station {
    /// Creates the driver on first use; the radio stack stays unallocated
    /// while Wi-Fi is off.
    create: Option<Box<dyn FnOnce() -> Result<(Driver, Watch), String>>>,
    driver: Option<Driver>,
    _watch: Option<Watch>,
    /// Set by the driver when a connection attempt or the link ends.
    dropped: Arc<AtomicBool>,
    /// The target is the one access point last joined, taken without a scan
    /// to confirm it is in range or still the strongest.
    direct: bool,
    saved: Saved,
    power: StationPower,
    epoch: Instant,
    visible: Vec<Visible>,
    scanning: bool,
    settings_scan: bool,
    /// The network being joined or joined.
    target: Option<String>,
    online: bool,
    changed: bool,
    clock: Option<crate::clock::Service>,
    next_clock_attempt: Instant,
    retry: Retry,
    started: Instant,
    next_poll: Instant,
    next_scan: Instant,
    search: Search,
    /// Whether modem sleep is off; see [`Self::set_attentive`].
    attentive: bool,
    // A temporary AP suspends station retries without changing saved settings.
    hotspot: bool,
}

impl Station {
    pub fn open(modem: impl WifiModemPeripheral + 'static) -> Self {
        let saved = match load() {
            Ok(saved) => saved,
            Err(error) => {
                log::warn!("Saved Wi-Fi networks unavailable: {error}");
                Saved::default()
            }
        };
        let now = Instant::now();
        let dropped = Arc::new(AtomicBool::new(false));
        let observed = dropped.clone();
        let mut station = Self {
            create: Some(Box::new(move || {
                let event_loop = EspSystemEventLoop::take().map_err(|e| e.to_string())?;
                let watch = event_loop
                    .subscribe::<esp_idf_svc::wifi::WifiEvent, _>(move |event| {
                        let esp_idf_svc::wifi::WifiEvent::StaDisconnected(end) = event else {
                            return;
                        };
                        log::info!(
                            "Wi-Fi link ended: reason {} at {} dBm",
                            end.reason(),
                            end.rssi()
                        );
                        observed.store(true, Ordering::Release);
                    })
                    .map_err(|e| e.to_string())?;
                let driver = EspWifi::new(modem, event_loop, None).map_err(|e| e.to_string())?;
                // The driver must not keep its own copy of credentials in NVS.
                sys::esp!(unsafe {
                    sys::esp_wifi_set_storage(sys::wifi_storage_t_WIFI_STORAGE_RAM)
                })
                .map_err(|e| e.to_string())?;
                Ok((driver, watch))
            })),
            driver: None,
            _watch: None,
            dropped,
            direct: false,
            saved,
            power: StationPower::default(),
            epoch: now,
            visible: Vec::new(),
            scanning: false,
            settings_scan: false,
            target: None,
            online: false,
            changed: false,
            clock: None,
            next_clock_attempt: now,
            retry: Retry::default(),
            started: now,
            next_poll: now,
            next_scan: now,
            search: Search::default(),
            attentive: false,
            hotspot: false,
        };
        if station.can_connect()
            && let Err(error) = station.start()
        {
            log::warn!("Wi-Fi unavailable: {error}");
        }
        station.publish_link();
        station
    }

    pub fn can_connect(&self) -> bool {
        self.enabled() && !self.saved.is_empty() && !self.hotspot
    }

    fn publish_link(&self) {
        let state = if self.hotspot {
            HOTSPOT
        } else if !self.enabled() {
            OFF
        } else if self.saved.is_empty() {
            NO_PROFILE
        } else if self.online && self.power.running() {
            ONLINE
        } else {
            WAITING
        };
        LINK.store(state, Ordering::Release);
    }

    fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis().min(u64::MAX as u128) as u64
    }

    /// Runs once per main-loop pass and immediately after user input.
    /// Browsing local books never keeps the radio running.
    pub fn maintain(&mut self, networking: bool, settings_input: bool) -> bool {
        let demand = if self.hotspot {
            Demand::Hotspot
        } else if networking {
            Demand::Network
        } else if settings_input {
            Demand::Settings
        } else {
            Demand::Idle
        };
        let now = self.now_ms();
        let result = match self.power.poll(now, &self.saved, demand) {
            PowerAction::Start => self.start(),
            PowerAction::Stop => self.park(),
            PowerAction::None => Ok(()),
        };
        if let Err(error) = result {
            self.power.failed(now);
            log::warn!("Wi-Fi power: {error}");
        }
        self.set_attentive(networking);
        self.hotspot || self.attentive
    }

    fn ensure_driver(&mut self) -> Result<(), String> {
        if self.driver.is_none() {
            let create = self.create.take().ok_or("Wi-Fi driver unavailable")?;
            let (mut driver, watch) = create()?;
            self._watch = Some(watch);
            driver
                .set_configuration(&Configuration::Client(ClientConfiguration::default()))
                .map_err(|e| e.to_string())?;
            self.driver = Some(driver);
        }
        Ok(())
    }

    fn start(&mut self) -> Result<(), String> {
        self.ensure_driver()?;
        let driver = self.driver.as_mut().expect("driver created");
        if !driver.is_started().map_err(|e| e.to_string())? {
            driver.start().map_err(|e| e.to_string())?;
            unsafe { sys::esp_wifi_set_ps(DOZING) };
            self.attentive = false;
        }
        let now = Instant::now();
        self.power.started(self.now_ms());
        self.next_clock_attempt = now;
        self.next_poll = now;
        self.next_scan = now;
        self.search.start_over();
        self.changed = true;
        self.rejoin();
        self.publish_link();
        Ok(())
    }

    /// Goes straight to the access point last joined, on the channel it was
    /// on. The scan that otherwise comes first takes about three seconds, and
    /// waits for the event loop, which a book being opened holds up for
    /// longer. If the access point does not answer, or the link to it is
    /// lost later, [`Self::poll`] scans and chooses again.
    fn rejoin(&mut self) {
        if self.target.is_some() {
            return;
        }
        let Some((point, ssid)) = last() else {
            return;
        };
        if self.apply(&ssid, Some(point)).is_err() {
            return;
        }
        self.dropped.store(false, Ordering::Release);
        let driver = self.driver.as_mut().expect("applied to a driver");
        match driver.connect() {
            Ok(()) => {
                self.retry.begun(0);
                self.direct = true;
            }
            Err(_) => self.target = None,
        }
    }

    /// Keeps the radio awake while network work is in flight. Modem sleep
    /// between beacons loses or delays enough inbound packets on a weak link
    /// to time out name lookups and stall transfers.
    fn set_attentive(&mut self, attentive: bool) {
        if self.hotspot || !self.power.running() || self.attentive == attentive {
            return;
        }
        let mode = if attentive {
            sys::wifi_ps_type_t_WIFI_PS_NONE
        } else {
            DOZING
        };
        if unsafe { sys::esp_wifi_set_ps(mode) } == sys::ESP_OK {
            self.attentive = attentive;
        }
        // A request is reason to look for a network now.
        if attentive && self.target.is_none() {
            self.search.start_over();
            self.next_scan = self.next_scan.min(Instant::now());
        }
    }

    pub fn enabled(&self) -> bool {
        self.saved.enabled()
    }

    pub fn is_idle(&self) -> bool {
        self.enabled() && !self.hotspot && !self.power.running()
    }

    pub fn is_retrying(&self) -> bool {
        self.target.is_some() && self.retry.is_retrying()
    }

    pub fn open_settings(&mut self) -> Result<(), String> {
        if !self.enabled() || self.hotspot {
            return Ok(());
        }
        if !self.power.running() {
            self.start()?;
        }
        if self.visible.is_empty() && !self.attentive {
            self.scan()?;
        }
        Ok(())
    }

    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), String> {
        if self.hotspot {
            return Err("Finish Wi-Fi transfer first".into());
        }
        if enabled != self.enabled() {
            self.saved.set_enabled(enabled);
            if let Err(error) = store(&self.saved) {
                self.saved.set_enabled(!enabled);
                return Err(error);
            }
            self.changed = true;
            self.publish_link();
        }
        if enabled {
            self.open_settings()
        } else {
            self.park()
        }
    }

    /// Starts a scan; results arrive through [`Self::poll`].
    pub fn scan(&mut self) -> Result<(), String> {
        if !self.enabled() || self.hotspot {
            return Err("Wi-Fi is off".into());
        }
        if !self.power.running() {
            self.start()?;
        }
        if self.scanning {
            return Ok(());
        }
        if self.target.is_some() && !self.online && !self.is_retrying() {
            // ESP-IDF rejects scans during association. Let a fast rejoin
            // finish, or fall back to the normal scan if that AP is gone.
            self.settings_scan = true;
            return Ok(());
        }
        self.settings_scan = false;
        let driver = self.driver.as_mut().ok_or("Wi-Fi is off")?;
        driver
            .start_scan(&ScanConfig::default(), false)
            .map_err(|e| format!("Wi-Fi scan: {e}"))?;
        self.scanning = true;
        self.changed = true;
        Ok(())
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning || self.settings_scan
    }
    pub fn visible(&self) -> &[Visible] {
        &self.visible
    }
    pub fn is_saved(&self, ssid: &str) -> bool {
        self.saved.password(ssid).is_some()
    }
    /// Whether the view of networks or the connection changed since last asked.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Joins a network, remembering `password` when given and otherwise
    /// using the remembered one.
    pub fn join(&mut self, ssid: &str, password: Option<&str>) -> Result<(), String> {
        if !self.enabled() || self.hotspot {
            return Err("Wi-Fi is off".into());
        }
        if !self.power.running() {
            self.start()?;
        }
        if let Some(password) = password
            && self.saved.password(ssid) != Some(password)
        {
            self.saved
                .remember(ssid, password)
                .map_err(|error| format!("Invalid network or password: {error:?}"))?;
            store(&self.saved)?;
        }
        let result = self.apply(ssid, None);
        self.publish_link();
        result
    }

    pub fn forget(&mut self, ssid: &str) -> Result<(), String> {
        if self.saved.forget(ssid) {
            store(&self.saved)?;
        }
        if self.target.as_deref() == Some(ssid) {
            self.target = None;
            self.online = false;
            if let Some(driver) = &mut self.driver {
                let _ = driver.disconnect();
            }
        }
        self.changed = true;
        self.publish_link();
        Ok(())
    }

    fn apply(&mut self, ssid: &str, point: Option<Point>) -> Result<(), String> {
        let password = self
            .saved
            .password(ssid)
            .ok_or("Network is not remembered")?;
        let driver = self.driver.as_mut().ok_or("Wi-Fi is off")?;
        let _ = driver.disconnect();
        let mut configuration = Configuration::Client(ClientConfiguration {
            ssid: ssid.try_into().map_err(|_| "Invalid SSID length")?,
            password: password.try_into().map_err(|_| "Invalid password length")?,
            // The weakest security accepted from the access point.
            auth_method: if password.is_empty() {
                AuthMethod::None
            } else {
                AuthMethod::WPA2Personal
            },
            // One access point is joined without listening for others;
            // otherwise the strongest after every channel has been heard.
            bssid: point.map(|point| point.address),
            channel: point.map(|point| point.channel),
            scan_method: match point {
                Some(_) => ScanMethod::FastScan,
                None => ScanMethod::default(),
            },
            ..Default::default()
        });
        let configured = driver.set_configuration(&configuration);
        // Zero bytes preserve UTF-8 validity. Native SDK copies remain until driver teardown.
        if let Configuration::Client(config) = &mut configuration {
            unsafe {
                config.password.as_mut_str().as_bytes_mut().zeroize();
                config.ssid.as_mut_str().as_bytes_mut().zeroize();
            }
        }
        configured.map_err(|e| e.to_string())?;
        // The wrapper leaves the listen interval at the driver's default.
        unsafe {
            let mut native: sys::wifi_config_t = core::mem::zeroed();
            if sys::esp_wifi_get_config(sys::wifi_interface_t_WIFI_IF_STA, &mut native)
                == sys::ESP_OK
            {
                native.sta.listen_interval = LISTEN_BEACONS;
                sys::esp_wifi_set_config(sys::wifi_interface_t_WIFI_IF_STA, &mut native);
            }
            // The copy holds the password.
            core::ptr::write_volatile(&mut native, core::mem::zeroed());
        }
        let now = Instant::now();
        self.target = Some(ssid.into());
        self.direct = false;
        self.online = false;
        self.retry = Retry::default();
        self.started = now;
        self.next_poll = now;
        self.changed = true;
        Ok(())
    }

    fn finish_scan(&mut self) {
        let Some(driver) = &mut self.driver else {
            return;
        };
        if !driver.is_scan_done().unwrap_or(false) {
            return;
        }
        self.scanning = false;
        self.changed = true;
        // A look asked for from the menu is not followed at once by another.
        self.next_scan = self.next_scan.max(Instant::now() + Duration::from_secs(30));
        let found = match driver.get_scan_result() {
            Ok(found) => found,
            Err(error) => {
                log::warn!("Wi-Fi scan results: {error}");
                return;
            }
        };
        let mut visible: Vec<Visible> = Vec::new();
        for point in found {
            let ssid = point.ssid.as_str();
            if ssid.is_empty() || ssid.chars().any(char::is_control) {
                continue;
            }
            let secured = !matches!(point.auth_method, None | Some(AuthMethod::None));
            match visible.iter_mut().find(|known| known.ssid == ssid) {
                Some(known) => {
                    if point.signal_strength > known.signal {
                        known.signal = point.signal_strength;
                        known.secured = secured;
                    }
                }
                None => visible.push(Visible {
                    ssid: ssid.into(),
                    secured,
                    signal: point.signal_strength,
                }),
            }
        }
        // Even a weak saved AP must survive the screen's result cap.
        visible.sort_by_key(|network| {
            (
                !self.is_saved(&network.ssid),
                std::cmp::Reverse(network.signal),
            )
        });
        visible.truncate(MAX_VISIBLE);
        self.visible = visible;
        if self.target.is_none() {
            let choice = self
                .saved
                .choose(self.visible.iter().map(|n| (n.ssid.as_str(), n.signal)))
                .map(str::to_owned);
            if let Some(ssid) = choice
                && let Err(error) = self.apply(&ssid, None)
            {
                log::warn!("Wi-Fi: {error}");
            }
        }
    }

    pub fn poll(&mut self) {
        let now = Instant::now();
        if self.hotspot || !self.power.running() || !self.enabled() || now < self.next_poll {
            return;
        }
        self.next_poll = now + Duration::from_millis(250);
        self.poll_station(now);
        self.publish_link();
    }

    fn poll_station(&mut self, now: Instant) {
        if self.scanning {
            self.finish_scan();
            return;
        }
        if self.direct && self.dropped.swap(false, Ordering::AcqRel) {
            // The access point last joined is not there; see what is.
            self.target = None;
            self.direct = false;
            self.online = false;
            self.next_scan = now;
            self.search.start_over();
            self.changed = true;
        }
        if self.target.is_none() {
            // Look for a remembered network now and then while idle.
            if self.saved.enabled() && !self.saved.is_empty() && now >= self.next_scan {
                self.next_scan = now + Duration::from_millis(self.search.wait());
                if let Err(error) = self.scan() {
                    log::warn!("{error}");
                }
            }
            return;
        }
        let driver = self.driver.as_mut().expect("driver checked");
        let elapsed = now
            .duration_since(self.started)
            .as_millis()
            .min(u64::MAX as u128) as u64;
        let up = driver.is_up().unwrap_or(false);
        if !self.direct && self.dropped.swap(false, Ordering::AcqRel) && !up && !self.online {
            self.retry.failed(elapsed);
            self.changed = true;
        }
        if up != self.online {
            self.online = up;
            self.changed = true;
            if up {
                remember(self.target.as_deref().expect("target checked"));
            }
        }
        if up && self.clock.is_none() && now >= self.next_clock_attempt {
            self.next_clock_attempt = now + Duration::from_secs(60);
            match crate::clock::Service::start() {
                Ok(clock) => self.clock = Some(clock),
                Err(error) => log::warn!("{error}"),
            }
        }
        if let Some(clock) = &mut self.clock {
            clock.poll();
        }
        match self.retry.poll(elapsed, up) {
            Action::None => {}
            Action::Connect => {
                self.dropped.store(false, Ordering::Release);
                if let Err(error) = driver.connect() {
                    log::warn!("Wi-Fi connection attempt failed: {error}");
                    self.retry.failed(elapsed);
                    self.changed = true;
                }
            }
            Action::Disconnect => {
                self.changed = true;
                let _ = driver.disconnect();
            }
        }
        if self.settings_scan
            && !self.attentive
            && (up || self.is_retrying())
            && let Err(error) = self.scan()
        {
            log::warn!("{error}");
        }
    }

    pub fn address(&self) -> Option<std::net::Ipv4Addr> {
        if self.hotspot || !self.online || !self.enabled() {
            return None;
        }
        let driver = self.driver.as_ref()?;
        if !driver.is_up().ok()? {
            return None;
        }
        driver.sta_netif().get_ip_info().ok().map(|info| info.ip)
    }

    /// The joined network, if the link is up.
    pub fn connected(&self) -> Option<&str> {
        self.target.as_deref().filter(|_| self.online)
    }
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    pub fn label(&self) -> &'static str {
        if self.hotspot {
            "Wi-Fi AP"
        } else if !self.enabled() {
            "Wi-Fi off"
        } else if self.is_idle() || self.target.is_none() {
            "Wi-Fi idle"
        } else if self.retry.is_online() && !crate::clock::ready() {
            "Wi-Fi online, time?"
        } else {
            self.retry.label()
        }
    }

    /// A stop for deep sleep may be rolled back. Only parking changes the
    /// station's desired power state and never the persisted user setting.
    fn park(&mut self) -> Result<(), String> {
        self.stop()?;
        self.power.stopped();
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), String> {
        self.clock.take();
        if let Some(driver) = &mut self.driver
            && driver.is_started().map_err(|e| e.to_string())?
        {
            driver.stop().map_err(|e| format!("Wi-Fi shutdown: {e}"))?;
        }
        self.online = false;
        self.target = None;
        self.direct = false;
        self.visible.clear();
        self.scanning = false;
        self.settings_scan = false;
        self.attentive = false;
        self.retry = Retry::default();
        self.changed = true;
        self.dropped.store(false, Ordering::Release);
        self.publish_link();
        Ok(())
    }

    pub fn start_transfer(
        &mut self,
        language: &'static str,
        workshop: bool,
    ) -> Result<crate::transfer::Session, String> {
        if self.hotspot {
            return Err("Finish Wi-Fi transfer first".into());
        }
        self.ensure_driver()?;
        self.clock.take();
        self.target = None;
        self.scanning = false;
        self.direct = false;
        self.online = false;
        self.hotspot = true;
        self.changed = true;
        self.publish_link();
        let driver = self.driver.as_mut().expect("driver created");
        let result = start_access_point(driver, language, workshop);
        if result.is_err() {
            self.end_transfer()?;
        }
        result
    }

    /// The receiver has already closed all sockets before we switch the
    /// interface back. Restore the station only if it was enabled before.
    pub fn end_transfer(&mut self) -> Result<(), String> {
        self.stop()?;
        let driver = self.driver.as_mut().ok_or("Wi-Fi unavailable")?;
        driver
            .set_configuration(&Configuration::Client(ClientConfiguration::default()))
            .map_err(|e| e.to_string())?;
        self.hotspot = false;
        self.changed = true;
        self.dropped.store(false, Ordering::Release);
        self.publish_link();
        self.resume_after_sleep()
    }

    pub fn resume_after_sleep(&mut self) -> Result<(), String> {
        if !self.enabled() || !self.power.running() {
            return Ok(());
        }
        self.start().map_err(|e| {
            self.power.stopped();
            format!("Wi-Fi restart: {e}")
        })
    }
}

fn start_access_point(
    driver: &mut Driver,
    language: &'static str,
    workshop: bool,
) -> Result<crate::transfer::Session, String> {
    // Use the hardware RNG while the radio is on. Merely starting the STA
    // driver doesn't join a network. No credentials are written to NVS.
    if !driver.is_started().map_err(|e| e.to_string())? {
        driver.start().map_err(|e| e.to_string())?;
    }
    let mut random = [0u8; 30];
    unsafe { sys::esp_fill_random(random.as_mut_ptr().cast(), random.len()) };
    driver.stop().map_err(|e| e.to_string())?;
    let ssid = format!("FolioInk-{:02X}{:02X}", random[0], random[1]);
    let password: String = random[2..14]
        .iter()
        .map(|n| b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"[usize::from(n & 31)] as char)
        .collect();
    let editor = workshop.then(|| {
        let site = crate::workshop_http::Workshop::new(random[14..].try_into().unwrap(), language);
        let handler: crate::transfer::Editor =
            Box::new(move |stream, host, root, stop| site.serve(stream, host, root, stop));
        handler
    });
    random.zeroize();
    // The high-level AP configuration derives Debug including its password.
    // Pass the temporary secret directly to the IDF driver instead.
    let mut ap = sys::wifi_ap_config_t {
        channel: 6,
        ssid_len: ssid.len() as u8,
        authmode: sys::wifi_auth_mode_t_WIFI_AUTH_WPA2_PSK,
        pairwise_cipher: sys::wifi_cipher_type_t_WIFI_CIPHER_TYPE_CCMP,
        max_connection: 1,
        beacon_interval: 100,
        dtim_period: 1,
        ..Default::default()
    };
    ap.ssid[..ssid.len()].copy_from_slice(ssid.as_bytes());
    ap.password[..password.len()].copy_from_slice(password.as_bytes());
    sys::esp!(unsafe { sys::esp_wifi_set_mode(sys::wifi_mode_t_WIFI_MODE_AP) })
        .map_err(|e| e.to_string())?;
    let mut config = sys::wifi_config_t { ap };
    let configured =
        unsafe { sys::esp_wifi_set_config(sys::wifi_interface_t_WIFI_IF_AP, &mut config) };
    ap.password.zeroize();
    unsafe { config.ap.password.zeroize() };
    sys::esp!(configured).map_err(|e| e.to_string())?;
    driver.start().map_err(|e| e.to_string())?;
    // AP_START is asynchronous. Wait briefly for the default DHCP netif.
    for _ in 0..40 {
        if driver.ap_netif().is_up().unwrap_or(false)
            && let Ok(info) = driver.ap_netif().get_ip_info()
        {
            return crate::transfer::Session::start(info.ip, ssid, password, language, editor)
                .map_err(|e| e.to_string());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("Wi-Fi AP unavailable".into())
}

/// Reads the remembered networks, first moving a `wifi.json` from the SD
/// card into internal storage.
fn load() -> Result<Saved, String> {
    if let Ok(bytes) = std::fs::read(LEGACY_FILE) {
        let mut saved = match crate::nvs::get(SETTING)? {
            Some(bytes) => Saved::parse(&bytes).map_err(|e| format!("{e:?}"))?,
            None => Saved::default(),
        };
        match Credentials::parse(&bytes) {
            Ok(credentials) => {
                saved
                    .remember(credentials.ssid(), credentials.password())
                    .map_err(|e| format!("{e:?}"))?;
                saved.set_enabled(true);
                store(&saved)?;
                log::info!("Moved the SD card's Wi-Fi network into internal settings");
            }
            Err(error) => log::warn!("Ignoring invalid {LEGACY_FILE}: {error:?}"),
        }
        let mut bytes = bytes;
        bytes.zeroize();
        std::fs::remove_file(LEGACY_FILE)
            .map_err(|e| format!("Cannot remove {LEGACY_FILE}: {e}"))?;
        return Ok(saved);
    }
    match crate::nvs::get(SETTING)? {
        Some(bytes) => Saved::parse(&bytes).map_err(|error| format!("{error:?}")),
        None => Ok(Saved::default()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Point {
    channel: u8,
    address: [u8; 6],
}

/// The access point last joined and the name of its network.
fn last() -> Option<(Point, String)> {
    let bytes = crate::nvs::get(LAST).ok()??;
    let (channel, rest) = bytes.split_first()?;
    let (address, ssid) = rest.split_first_chunk()?;
    let point = Point {
        channel: *channel,
        address: *address,
    };
    Some((point, std::str::from_utf8(ssid).ok()?.to_owned()))
}

/// The name of the network last joined: the one the reader is on while the
/// link is up.
pub fn last_network() -> Option<String> {
    last().map(|(_, ssid)| ssid)
}

/// Records the joined access point, if it changed.
fn remember(ssid: &str) {
    let mut info = sys::wifi_ap_record_t::default();
    if unsafe { sys::esp_wifi_sta_get_ap_info(&mut info) } != sys::ESP_OK {
        return;
    }
    let point = Point {
        channel: info.primary,
        address: info.bssid,
    };
    if last().is_some_and(|(known, name)| known == point && name == ssid) {
        return;
    }
    let mut bytes = vec![point.channel];
    bytes.extend_from_slice(&point.address);
    bytes.extend_from_slice(ssid.as_bytes());
    if let Err(error) = crate::nvs::set(LAST, &bytes) {
        log::warn!("Cannot remember the Wi-Fi access point: {error}");
    }
}

fn store(saved: &Saved) -> Result<(), String> {
    crate::nvs::set(SETTING, &saved.to_bytes())
}

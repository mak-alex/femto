//! USB and network settings edited on the device.
use crate::panel::Screen;
use crate::services::{Form, Kind};
use folioink_reader::ui::{DeviceEvent, DeviceRow, DeviceRowKind, Language, ReaderUi};

#[path = "wifi_menu.rs"]
mod wifi_menu;
use wifi_menu::{Connection, Network};

fn wifi_error(lang: Language) -> String {
    lang.tr3("Wi-Fi недоступен", "Wi-Fi unavailable", "Wi-Fi қолжетімсіз")
        .into()
}

fn check_busy(network_busy: bool, lang: Language) -> Result<(), String> {
    if network_busy {
        Err(lang
            .tr3(
                "Сеть занята. Повторите позже",
                "Network busy. Try again later",
                "Желі бос емес. Кейін қайталаңыз",
            )
            .into())
    } else {
        Ok(())
    }
}

// Only translate the service schema. Its values include user-supplied text.
fn service_label(lang: Language, key: &'static str) -> &'static str {
    match key {
        "KOReader sync" => lang.tr3("Синхронизация KOReader", key, "KOReader синхрондауы"),
        "Server" => lang.tr3("Сервер", key, "Сервер"),
        "Username" => lang.tr3("Имя пользователя", key, "Пайдаланушы аты"),
        "Password" => lang.tr3("Пароль", key, "Құпиясөз"),
        "HTTPS token" => lang.tr3("Токен HTTPS", key, "HTTPS токені"),
        "Invalid FolioWake address" => lang.tr3(
            "Проверьте адрес FolioWake",
            key,
            "FolioWake мекенжайын тексеріңіз",
        ),
        "FolioWake token requires HTTPS" => {
            lang.tr3("Для токена нужен HTTPS", key, "Токен үшін HTTPS қажет")
        }
        "Allow plain HTTP" => lang.tr3("Разрешить HTTP", key, "HTTP рұқсат ету"),
        "Reach through tailnet" => lang.tr3("Через Tailnet", key, "Tailnet арқылы"),
        "Catalog" => lang.tr3("Каталог", key, "Каталог"),
        "Address" => lang.tr3("Адрес", key, "Мекенжай"),
        "Coordinator" => lang.tr3("Координатор", key, "Үйлестіруші"),
        "Port" => lang.tr3("Порт", key, "Порт"),
        "Device name" => lang.tr3("Имя устройства", key, "Құрылғы атауы"),
        "Auth key" => lang.tr3("Ключ доступа", key, "Кіру кілті"),
        _ => key,
    }
}

enum Page {
    Root,
    Storage,
    CheckCard,
    Transfer,
    Workshop,
    Wifi,
    Network(String),
    /// One service's settings, loaded when the page opens.
    Service(Box<dyn Form>),
}

/// What activating or filling a row does on the current page.
enum Row {
    None,
    OpenStorage,
    StartStorage,
    RefreshLibrary,
    OpenTransfer,
    OpenWorkshop,
    StartTransfer,
    EndTransfer,
    OpenWifi,
    ToggleWifi,
    Scan,
    OpenNetwork(String),
    Connect,
    Password,
    Forget,
    OpenService(usize),
    /// A field of the open service.
    Field(usize),
    Restart,
}

pub struct Setup {
    page: Page,
    rows: Vec<Row>,
    open: bool,
    from_catalog: bool,
    from_workshop: bool,
    /// Service settings changed; services read them at startup.
    restart_needed: bool,
    transfer: Option<crate::transfer::Session>,
    storage_requested: bool,
    received: usize,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            page: Page::Root,
            rows: Vec::new(),
            open: false,
            from_catalog: false,
            from_workshop: false,
            restart_needed: false,
            transfer: None,
            storage_requested: false,
            received: 0,
        }
    }
}

fn row(label: impl Into<String>, kind: DeviceRowKind) -> DeviceRow {
    DeviceRow {
        label: label.into(),
        kind,
    }
}

impl Setup {
    pub fn review_card(&mut self, screen: &mut Screen, ui: &mut ReaderUi) -> Result<(), String> {
        self.open = true;
        self.from_catalog = false;
        self.page = Page::CheckCard;
        self.show(screen, ui)
    }

    pub fn take_storage_request(&mut self) -> bool {
        std::mem::take(&mut self.storage_requested)
    }

    pub fn configuring_wifi(&self) -> bool {
        self.open && matches!(self.page, Page::Wifi | Page::Network(_))
    }

    pub fn open_wifi(&mut self, screen: &mut Screen, ui: &mut ReaderUi) -> Result<(), String> {
        self.from_catalog = true;
        self.open = true;
        self.page = Page::Wifi;
        let result = screen
            .wifi()
            .ok_or_else(|| wifi_error(ui.language()))?
            .open_settings()
            .map_err(|_| wifi_error(ui.language()));
        self.show(screen, ui)?;
        result
    }

    pub fn transferring(&self) -> bool {
        self.transfer.is_some()
    }

    /// Close the hotspot before replacing its panel so any received books
    /// still trigger the normal library scan.
    pub fn leave_for_home(&mut self, screen: &mut Screen, ui: &mut ReaderUi) -> Result<(), String> {
        self.open = false;
        self.from_catalog = false;
        self.from_workshop = false;
        self.page = Page::Root;
        self.rows.clear();
        self.finish_transfer(screen, ui)
    }

    fn finish_transfer(&mut self, screen: &mut Screen, ui: &mut ReaderUi) -> Result<(), String> {
        let Some(mut session) = self.transfer.take() else {
            return Ok(());
        };
        session.close();
        self.received = session.received();
        self.page = Page::Root;
        let restored = screen
            .wifi()
            .ok_or_else(|| wifi_error(ui.language()))?
            .end_transfer();
        if self.from_workshop && ui.is_device_open() {
            self.open = false;
            self.from_workshop = false;
            ui.close_device();
        } else if self.received > 0 && ui.is_device_open() {
            self.open = false;
            ui.close_device();
            ui.open_library();
            ui.rescan_library().map_err(|e| e.to_string())?;
        }
        restored
    }

    pub fn event(
        &mut self,
        event: DeviceEvent,
        screen: &mut Screen,
        ui: &mut ReaderUi,
        network_busy: bool,
    ) -> Result<(), String> {
        let result = self.handle(event, screen, ui, network_busy);
        if self.open {
            self.show(screen, ui)?;
        }
        result
    }

    fn handle(
        &mut self,
        event: DeviceEvent,
        screen: &mut Screen,
        ui: &mut ReaderUi,
        network_busy: bool,
    ) -> Result<(), String> {
        let lang = ui.language();
        let has_card = screen.storage.is_some();
        let wifi = screen.wifi().ok_or_else(|| wifi_error(ui.language()))?;
        match event {
            DeviceEvent::Open | DeviceEvent::Workshop => {
                if self.transferring() {
                    return Ok(());
                }
                self.from_catalog = false;
                self.from_workshop = matches!(event, DeviceEvent::Workshop);
                self.page = if self.from_workshop {
                    Page::Workshop
                } else {
                    Page::Root
                };
                self.open = true;
            }
            DeviceEvent::Back => match self.page {
                Page::Wifi if self.from_catalog => {
                    self.open = false;
                    self.from_catalog = false;
                    self.page = Page::Root;
                    ui.return_to_catalog();
                }
                Page::Root => {
                    self.open = false;
                    ui.close_device();
                }
                Page::CheckCard => {
                    self.open = false;
                    ui.open_library();
                }
                Page::Transfer | Page::Workshop if self.transferring() => {
                    return self.finish_transfer(screen, ui);
                }
                Page::Workshop if self.from_workshop => {
                    self.open = false;
                    self.from_workshop = false;
                    self.page = Page::Root;
                    ui.close_device();
                }
                Page::Wifi | Page::Service(_) | Page::Transfer | Page::Workshop | Page::Storage => {
                    self.page = Page::Root
                }
                Page::Network(_) => self.page = Page::Wifi,
            },
            DeviceEvent::Activate(index) => match self.rows.get(index).unwrap_or(&Row::None) {
                Row::OpenStorage => self.page = Page::Storage,
                Row::StartStorage => self.storage_requested = true,
                Row::RefreshLibrary => {
                    self.open = false;
                    ui.open_library();
                    ui.rescan_library().map_err(|e| e.to_string())?;
                }
                Row::OpenTransfer => self.page = Page::Transfer,
                Row::OpenWorkshop => self.page = Page::Workshop,
                Row::StartTransfer => {
                    if !has_card {
                        return Err(lang
                            .tr3(
                                "Вставьте карту памяти",
                                "Insert an SD card",
                                "SD картасын салыңыз",
                            )
                            .into());
                    }
                    if network_busy {
                        return Err(lang
                            .tr3(
                                "Дождитесь завершения загрузки",
                                "Network busy",
                                "Желі бос емес",
                            )
                            .into());
                    }
                    self.received = 0;
                    self.transfer = Some(
                        wifi.start_transfer(lang.code(), matches!(self.page, Page::Workshop))?,
                    );
                }
                Row::EndTransfer => return self.finish_transfer(screen, ui),
                Row::OpenWifi => {
                    self.page = Page::Wifi;
                    wifi.open_settings()
                        .map_err(|_| wifi_error(ui.language()))?;
                }
                Row::ToggleWifi => {
                    check_busy(network_busy, lang)?;
                    wifi.set_enabled(!wifi.enabled())
                        .map_err(|_| wifi_error(ui.language()))?;
                }
                Row::Scan => {
                    check_busy(network_busy, lang)?;
                    if !wifi.is_scanning() {
                        wifi.scan().map_err(|_| {
                            lang.tr3(
                                "Поиск сетей недоступен",
                                "Cannot scan now",
                                "Желілер ізделмеді",
                            )
                        })?;
                    }
                }
                Row::OpenNetwork(ssid) => self.page = Page::Network(ssid.clone()),
                Row::Connect => {
                    check_busy(network_busy, lang)?;
                    if let Page::Network(ssid) = &self.page {
                        // Do not treat a newly protected or vanished network as open.
                        let password = if wifi.is_saved(ssid) {
                            None
                        } else if wifi.visible().iter().any(|n| &n.ssid == ssid && !n.secured) {
                            Some("")
                        } else {
                            return Err(lang
                                .tr3(
                                    "Выберите сеть ещё раз",
                                    "Select the network again",
                                    "Желіні қайта таңдаңыз",
                                )
                                .into());
                        };
                        wifi.join(ssid, password).map_err(|_| {
                            lang.tr3(
                                "Не удалось подключиться",
                                "Could not connect",
                                "Қосылу мүмкін болмады",
                            )
                        })?;
                        self.page = Page::Wifi;
                    }
                }
                Row::Forget => {
                    check_busy(network_busy, lang)?;
                    if let Page::Network(ssid) = &self.page {
                        wifi.forget(ssid).map_err(|_| {
                            lang.tr3(
                                "Не удалось забыть сеть",
                                "Could not forget network",
                                "Желі өшірілмеді",
                            )
                        })?;
                        self.page = Page::Wifi;
                    }
                }
                Row::OpenService(index) => {
                    let [catalog, kosync, tailnet] = crate::services::forms();
                    self.page = Page::Service(match index {
                        0 => catalog,
                        1 => kosync,
                        _ => tailnet,
                    });
                }
                Row::Field(field) => {
                    if let Page::Service(form) = &mut self.page {
                        form.toggle(*field);
                        form.store()?;
                        self.restart_needed = true;
                    }
                }
                Row::Restart => unsafe { esp_idf_svc::sys::esp_restart() },
                Row::None | Row::Password => {}
            },
            DeviceEvent::Text(index, text) => match (self.rows.get(index), &mut self.page) {
                (Some(Row::Password), Page::Network(ssid)) => {
                    let text = zeroize::Zeroizing::new(text);
                    check_busy(network_busy, lang)?;
                    wifi_menu::check_password(&text, lang)?;
                    wifi.join(ssid, Some(&text)).map_err(|_| {
                        lang.tr3(
                            "Не удалось подключиться",
                            "Could not connect",
                            "Қосылу мүмкін болмады",
                        )
                    })?;
                    self.page = Page::Wifi;
                }
                (Some(Row::Field(field)), Page::Service(form)) => {
                    form.set_text(*field, text);
                    form.store()?;
                    self.restart_needed = true;
                }
                _ => {}
            },
        }
        Ok(())
    }

    /// Refreshes the panel when scan results or the connection changed.
    /// Returns whether the view needs redrawing.
    pub fn poll(&mut self, screen: &mut Screen, ui: &mut ReaderUi) -> bool {
        let mut changed = screen.wifi().is_some_and(|wifi| wifi.take_changed());
        if let Some(session) = &self.transfer {
            if session.finished() || !ui.is_device_open() {
                if let Err(error) = self.finish_transfer(screen, ui) {
                    ui.show_error(error);
                    return true;
                }
                if !ui.is_device_open() {
                    self.open = false;
                    return true;
                }
                changed = true;
            } else if self.received != session.received() {
                self.received = session.received();
                changed = true;
            }
        }
        // The keyboard keeps the panel it was opened from.
        if !changed || !self.open || !ui.is_device_open() || ui.is_editing() {
            return false;
        }
        match self.show(screen, ui) {
            Ok(()) => true,
            Err(error) => {
                ui.show_error(error);
                true
            }
        }
    }

    fn show(&mut self, screen: &mut Screen, ui: &mut ReaderUi) -> Result<(), String> {
        let lang = ui.language();
        let address = screen.wifi().and_then(|wifi| wifi.address());
        let wifi = screen.wifi().ok_or_else(|| wifi_error(ui.language()))?;
        let connection = if !wifi.enabled() {
            Connection::Off
        } else if wifi.is_idle() {
            Connection::Idle
        } else if let Some(ssid) = wifi.connected() {
            Connection::Online(ssid)
        } else if let Some(ssid) = wifi.target() {
            if wifi.is_retrying() {
                Connection::Retrying(ssid)
            } else {
                Connection::Connecting(ssid)
            }
        } else {
            Connection::Disconnected
        };
        let status = connection.status(lang);
        let mut rows = Vec::new();
        let mut actions = Vec::new();
        let mut push = |label: String, kind: DeviceRowKind, action: Row| {
            rows.push(row(label, kind));
            actions.push(action);
        };
        let title = match &self.page {
            Page::Root => {
                push(
                    lang.tr3("USB-накопитель", "USB storage", "USB жинақтауышы")
                        .into(),
                    DeviceRowKind::Submenu,
                    Row::OpenStorage,
                );
                push(
                    lang.tr3("Передача книг", "Book transfer", "Кітап жіберу")
                        .into(),
                    DeviceRowKind::Submenu,
                    Row::OpenTransfer,
                );
                push(
                    lang.tr3("Веб-мастерская", "Web workshop", "Веб-шеберхана")
                        .into(),
                    DeviceRowKind::Submenu,
                    Row::OpenWorkshop,
                );
                push(
                    format!(
                        "Wi-Fi\n{status} {}",
                        connection.target().unwrap_or_default()
                    ),
                    DeviceRowKind::Submenu,
                    Row::OpenWifi,
                );
                for (index, form) in crate::services::forms().iter().enumerate() {
                    let state = if form.check().is_ok() {
                        lang.tr3("настроено", "set", "бапталған")
                    } else {
                        lang.tr3("не настроено", "not set", "бапталмаған")
                    };
                    push(
                        format!("{}\n{state}", service_label(lang, form.title())),
                        DeviceRowKind::Submenu,
                        Row::OpenService(index),
                    );
                }
                if self.restart_needed {
                    push(
                        lang.tr3(
                            "Применить и перезапустить",
                            "Restart to apply changes",
                            "Қолдану және қайта қосу",
                        )
                        .into(),
                        DeviceRowKind::Action,
                        Row::Restart,
                    );
                }
                lang.tr3("USB и сеть", "USB and network", "USB және желі")
                    .to_string()
            }
            Page::Storage => {
                for label in [
                    lang.tr3(
                        "Подключите кабель USB",
                        "Plug in the USB cable",
                        "USB кабелін қосыңыз",
                    ),
                    lang.tr3(
                        "ПК увидит всю карту памяти",
                        "The PC can edit the whole card",
                        "Компьютер картаны өзгерте алады",
                    ),
                    lang.tr3(
                        "Чтение приостановится",
                        "Reading will be paused",
                        "Оқу уақытша тоқтайды",
                    ),
                ] {
                    push(label.into(), DeviceRowKind::Info, Row::None);
                }
                push(
                    lang.tr3("Подключить", "Connect", "Қосу").into(),
                    DeviceRowKind::Action,
                    Row::StartStorage,
                );
                lang.tr3("USB-накопитель", "USB storage", "USB жинақтауышы")
                    .into()
            }
            Page::CheckCard => {
                for label in [
                    lang.tr3(
                        "Запись могла прерваться.",
                        "Some files may be incomplete.",
                        "Кей файлдар толық жазылмады.",
                    ),
                    lang.tr3(
                        "Проверьте карту памяти",
                        "Check the SD card before",
                        "Кітапхананы жаңартпас бұрын",
                    ),
                    lang.tr3(
                        "перед обновлением списка.",
                        "refreshing the library.",
                        "SD картасын тексеріңіз.",
                    ),
                ] {
                    push(label.into(), DeviceRowKind::Info, Row::None);
                }
                push(
                    lang.tr3(
                        "Обновить библиотеку",
                        "Refresh library",
                        "Кітапхананы жаңарту",
                    )
                    .into(),
                    DeviceRowKind::Action,
                    Row::RefreshLibrary,
                );
                lang.tr3("Ошибка USB", "USB transfer error", "USB арқылы беру қатесі")
                    .into()
            }
            Page::Transfer | Page::Workshop => {
                let info = DeviceRowKind::Info;
                let editor = matches!(self.page, Page::Workshop);
                let workshop = lang.tr3("Веб-мастерская", "Web workshop", "Веб-шеберхана");
                let expires = lang.tr3(
                    "До 10 мин бездействия",
                    "Closes after 10 min idle",
                    "Бос тұрса, 10 мин соң жабылады",
                );
                if let Some(session) = &self.transfer {
                    push(format!("Wi-Fi   {}", session.ssid), info.clone(), Row::None);
                    push(
                        format!(
                            "{}   {}",
                            lang.tr3("Пароль", "Password", "Құпиясөз"),
                            session.password
                        ),
                        info.clone(),
                        Row::None,
                    );
                    push(
                        lang.tr3(
                            "Откройте в браузере",
                            "Open in your browser",
                            "Браузерде ашыңыз",
                        )
                        .into(),
                        info.clone(),
                        Row::None,
                    );
                    push(
                        format!("http://{}/", session.address),
                        info.clone(),
                        Row::None,
                    );
                    push(
                        if editor {
                            expires.into()
                        } else {
                            format!(
                                "{}   {}",
                                lang.tr3("Получено книг", "Books received", "Алынған кітаптар"),
                                self.received
                            )
                        },
                        info,
                        Row::None,
                    );
                    push(
                        lang.tr3("Завершить", "Finish", "Аяқтау").into(),
                        DeviceRowKind::Action,
                        Row::EndTransfer,
                    );
                    if editor {
                        workshop
                    } else {
                        lang.tr3(
                            "Приём книг · 10 мин",
                            "Receiving · 10 min",
                            "Қабылдау · 10 мин",
                        )
                    }
                    .into()
                } else {
                    push(
                        lang.tr3(
                            "Создать точку доступа",
                            "Start hotspot",
                            "Қатынас нүктесін қосу",
                        )
                        .into(),
                        DeviceRowKind::Action,
                        Row::StartTransfer,
                    );
                    push(
                        if editor {
                            expires
                        } else {
                            lang.tr3(
                                "На 10 минут, без интернета",
                                "10 minutes, offline",
                                "10 минут, интернетсіз",
                            )
                        }
                        .into(),
                        info.clone(),
                        Row::None,
                    );
                    if editor {
                        push(
                            lang.tr3(
                                "Игры на карте и новые копии",
                                "Card games and new copies",
                                "Картадағы ойындар мен көшірмелер",
                            )
                            .into(),
                            info.clone(),
                            Row::None,
                        );
                    }
                    if wifi.enabled() {
                        push(
                            lang.tr3(
                                "Обычный Wi-Fi будет отключён",
                                "Pauses your Wi-Fi connection",
                                "Wi-Fi уақытша ажыратылады",
                            )
                            .into(),
                            info,
                            Row::None,
                        );
                    }
                    if editor {
                        workshop
                    } else {
                        lang.tr3("Передача книг", "Book transfer", "Кітап жіберу")
                    }
                    .into()
                }
            }
            Page::Service(form) => {
                for (index, field) in form.fields().into_iter().enumerate() {
                    let kind = match field.kind {
                        Kind::Text => DeviceRowKind::Text {
                            value: field.value,
                            secret: false,
                            limit: field.limit,
                        },
                        Kind::Secret => DeviceRowKind::Text {
                            value: field.value,
                            secret: true,
                            limit: field.limit,
                        },
                        Kind::Toggle(on) => DeviceRowKind::Toggle(on),
                    };
                    push(
                        service_label(lang, field.label).into(),
                        kind,
                        Row::Field(index),
                    );
                }
                let state = match form.check() {
                    Ok(()) if self.restart_needed => lang
                        .tr3(
                            "Готово после перезапуска",
                            "Ready after restart",
                            "Қайта қосқан соң дайын",
                        )
                        .to_string(),
                    Ok(()) => lang.tr3("Готово", "Ready", "Дайын").to_string(),
                    Err(error) => {
                        let message = match error.as_str() {
                            "Invalid FolioWake address" => {
                                service_label(lang, "Invalid FolioWake address")
                            }
                            "FolioWake token requires HTTPS" => {
                                service_label(lang, "FolioWake token requires HTTPS")
                            }
                            "No address" => {
                                lang.tr3("Введите адрес", "Enter address", "Мекенжай енгізіңіз")
                            }
                            _ => &error,
                        };
                        format!(
                            "{}: {message}",
                            lang.tr3("Не настроено", "Incomplete", "Бапталмаған")
                        )
                    }
                };
                push(state, DeviceRowKind::Info, Row::None);
                service_label(lang, form.title()).to_string()
            }
            Page::Wifi => {
                push(
                    "Wi-Fi".into(),
                    DeviceRowKind::Toggle(wifi.enabled()),
                    Row::ToggleWifi,
                );
                if wifi.enabled() {
                    if wifi.is_scanning() {
                        push(
                            lang.tr3("Ищу сети…", "Scanning…", "Ізделуде…").into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    } else if wifi.connected().is_none()
                        && wifi.target().is_some()
                        && !wifi.is_retrying()
                    {
                        push(
                            lang.tr3("Подключаюсь к сети…", "Connecting…", "Қосылуда…")
                                .into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    } else {
                        push(
                            lang.tr3("Обновить список", "Scan again", "Қайта іздеу")
                                .into(),
                            DeviceRowKind::Action,
                            Row::Scan,
                        );
                    }
                    let visible = wifi
                        .visible()
                        .iter()
                        .map(|n| Network {
                            ssid: &n.ssid,
                            saved: wifi.is_saved(&n.ssid),
                            secured: n.secured,
                            signal: Some(n.signal),
                        })
                        .collect();
                    let networks = wifi_menu::sorted(connection, visible);
                    if networks.is_empty() && !wifi.is_scanning() {
                        push(
                            lang.tr3("Сети не найдены", "No networks found", "Желі табылмады")
                                .into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    }
                    for network in networks {
                        let label =
                            format!("{}\n{}", network.ssid, network.status(connection, lang));
                        push(
                            label,
                            DeviceRowKind::Submenu,
                            Row::OpenNetwork(network.ssid.into()),
                        );
                    }
                } else {
                    push(
                        lang.tr3(
                            "Включите Wi-Fi для поиска сетей",
                            "Enable Wi-Fi to find networks",
                            "Желі іздеу үшін Wi-Fi қосыңыз",
                        )
                        .into(),
                        DeviceRowKind::Info,
                        Row::None,
                    );
                }
                "Wi-Fi".to_string()
            }
            Page::Network(ssid) => {
                let saved = wifi.is_saved(ssid);
                let secured = wifi
                    .visible()
                    .iter()
                    .find(|network| &network.ssid == ssid)
                    .is_none_or(|network| network.secured);
                let target = connection.target() == Some(ssid.as_str());
                if target {
                    push(status.into(), DeviceRowKind::Info, Row::None);
                    if let (Connection::Online(_), Some(ip)) = (connection, address) {
                        push(format!("IP  {ip}"), DeviceRowKind::Info, Row::None);
                    } else if matches!(connection, Connection::Retrying(_)) && secured {
                        push(
                            lang.tr3(
                                "Проверьте пароль и сигнал",
                                "Check password and signal",
                                "Құпиясөз бен сигналды тексеріңіз",
                            )
                            .into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    }
                }
                if (saved || !secured) && (!target || wifi.is_retrying()) {
                    let label = if target {
                        lang.tr3("Повторить", "Retry", "Қайталау")
                    } else {
                        lang.tr3("Подключиться", "Connect", "Қосу")
                    };
                    push(label.into(), DeviceRowKind::Action, Row::Connect);
                }
                if secured {
                    push(
                        if saved {
                            lang.tr3("Изменить пароль", "Change password", "Құпиясөзді өзгерту")
                        } else {
                            lang.tr3("Пароль", "Password", "Құпиясөз")
                        }
                        .into(),
                        DeviceRowKind::Text {
                            value: if saved { "set".into() } else { String::new() },
                            secret: true,
                            limit: 63,
                        },
                        Row::Password,
                    );
                }
                if saved {
                    push(
                        lang.tr3("Забыть сеть", "Forget this network", "Желіні ұмыту")
                            .into(),
                        DeviceRowKind::Action,
                        Row::Forget,
                    );
                }
                ssid.clone()
            }
        };
        self.rows = actions;
        ui.set_device_view(&title, rows).map_err(|e| e.to_string())
    }
}

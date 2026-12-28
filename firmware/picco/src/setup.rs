//! USB and network settings edited on the device.
use crate::panel::Screen;
use crate::services::{Form, Kind};
use femto_reader::ui::{DeviceEvent, DeviceRow, DeviceRowKind, Language, ReaderUi};

#[path = "wifi_menu.rs"]
mod wifi_menu;
use wifi_menu::{Connection, Network};

fn wifi_error(lang: Language) -> String {
    lang.tr("Wi-Fi недоступен", "Wi-Fi unavailable").into()
}

fn check_busy(network_busy: bool, lang: Language) -> Result<(), String> {
    if network_busy {
        Err(lang
            .tr(
                "Сеть занята. Повторите позже",
                "Network busy. Try again later",
            )
            .into())
    } else {
        Ok(())
    }
}

// Only translate the service schema. Its values include user-supplied text.
fn service_label(lang: Language, key: &'static str) -> &'static str {
    if lang == Language::English {
        return key;
    }
    match key {
        "KOReader sync" => "Синхронизация KOReader",
        "Server" => "Сервер",
        "Username" => "Имя пользователя",
        "Password" => "Пароль",
        "HTTPS token" => "Токен HTTPS",
        "Invalid FolioWake address" => "Проверьте адрес FolioWake",
        "FolioWake token requires HTTPS" => "Для токена нужен HTTPS",
        "Allow plain HTTP" => "Разрешить HTTP",
        "Reach through tailnet" => "Через Tailnet",
        "Catalog" => "Каталог",
        "Address" => "Адрес",
        "Coordinator" => "Координатор",
        "Port" => "Порт",
        "Device name" => "Имя устройства",
        "Auth key" => "Ключ доступа",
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
                        return Err(lang.tr("Вставьте карту памяти", "Insert an SD card").into());
                    }
                    if network_busy {
                        return Err(lang
                            .tr("Дождитесь завершения загрузки", "Network busy")
                            .into());
                    }
                    self.received = 0;
                    self.transfer = Some(wifi.start_transfer(
                        lang == Language::English,
                        matches!(self.page, Page::Workshop),
                    )?);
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
                        wifi.scan()
                            .map_err(|_| lang.tr("Поиск сетей недоступен", "Cannot scan now"))?;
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
                                .tr("Выберите сеть ещё раз", "Select the network again")
                                .into());
                        };
                        wifi.join(ssid, password)
                            .map_err(|_| lang.tr("Не удалось подключиться", "Could not connect"))?;
                        self.page = Page::Wifi;
                    }
                }
                Row::Forget => {
                    check_busy(network_busy, lang)?;
                    if let Page::Network(ssid) = &self.page {
                        wifi.forget(ssid).map_err(|_| {
                            lang.tr("Не удалось забыть сеть", "Could not forget network")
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
                    wifi.join(ssid, Some(&text))
                        .map_err(|_| lang.tr("Не удалось подключиться", "Could not connect"))?;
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
                    lang.tr("USB-накопитель", "USB storage").into(),
                    DeviceRowKind::Submenu,
                    Row::OpenStorage,
                );
                push(
                    lang.tr("Передача книг", "Book transfer").into(),
                    DeviceRowKind::Submenu,
                    Row::OpenTransfer,
                );
                push(
                    lang.tr("Веб-мастерская", "Web workshop").into(),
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
                        lang.tr("настроено", "set")
                    } else {
                        lang.tr("не настроено", "not set")
                    };
                    push(
                        format!("{}\n{state}", service_label(lang, form.title())),
                        DeviceRowKind::Submenu,
                        Row::OpenService(index),
                    );
                }
                if self.restart_needed {
                    push(
                        lang.tr("Применить и перезапустить", "Restart to apply changes")
                            .into(),
                        DeviceRowKind::Action,
                        Row::Restart,
                    );
                }
                lang.tr("USB и сеть", "USB and network").to_string()
            }
            Page::Storage => {
                for label in [
                    lang.tr("Подключите кабель USB", "Plug in the USB cable"),
                    lang.tr(
                        "ПК увидит всю карту памяти",
                        "The PC can edit the whole card",
                    ),
                    lang.tr("Чтение приостановится", "Reading will be paused"),
                ] {
                    push(label.into(), DeviceRowKind::Info, Row::None);
                }
                push(
                    lang.tr("Подключить", "Connect").into(),
                    DeviceRowKind::Action,
                    Row::StartStorage,
                );
                lang.tr("USB-накопитель", "USB storage").into()
            }
            Page::CheckCard => {
                for label in [
                    lang.tr("Запись могла прерваться.", "Some files may be incomplete."),
                    lang.tr("Проверьте карту памяти", "Check the SD card before"),
                    lang.tr("перед обновлением списка.", "refreshing the library."),
                ] {
                    push(label.into(), DeviceRowKind::Info, Row::None);
                }
                push(
                    lang.tr("Обновить библиотеку", "Refresh library").into(),
                    DeviceRowKind::Action,
                    Row::RefreshLibrary,
                );
                lang.tr("Ошибка USB", "USB transfer error").into()
            }
            Page::Transfer | Page::Workshop => {
                let info = DeviceRowKind::Info;
                let editor = matches!(self.page, Page::Workshop);
                let workshop = lang.tr("Веб-мастерская", "Web workshop");
                let expires = lang.tr("До 10 мин бездействия", "Closes after 10 min idle");
                if let Some(session) = &self.transfer {
                    push(format!("Wi-Fi   {}", session.ssid), info.clone(), Row::None);
                    push(
                        format!("{}   {}", lang.tr("Пароль", "Password"), session.password),
                        info.clone(),
                        Row::None,
                    );
                    push(
                        lang.tr("Откройте в браузере", "Open in your browser")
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
                                lang.tr("Получено книг", "Books received"),
                                self.received
                            )
                        },
                        info,
                        Row::None,
                    );
                    push(
                        lang.tr("Завершить", "Finish").into(),
                        DeviceRowKind::Action,
                        Row::EndTransfer,
                    );
                    if editor {
                        workshop
                    } else {
                        lang.tr("Приём книг · 10 мин", "Receiving · 10 min")
                    }
                    .into()
                } else {
                    push(
                        lang.tr("Создать точку доступа", "Start hotspot").into(),
                        DeviceRowKind::Action,
                        Row::StartTransfer,
                    );
                    push(
                        if editor {
                            expires
                        } else {
                            lang.tr("На 10 минут, без интернета", "10 minutes, offline")
                        }
                        .into(),
                        info.clone(),
                        Row::None,
                    );
                    if editor {
                        push(
                            lang.tr("Игры на карте и новые копии", "Card games and new copies")
                                .into(),
                            info.clone(),
                            Row::None,
                        );
                    }
                    if wifi.enabled() {
                        push(
                            lang.tr(
                                "Обычный Wi-Fi будет отключён",
                                "Pauses your Wi-Fi connection",
                            )
                            .into(),
                            info,
                            Row::None,
                        );
                    }
                    if editor {
                        workshop
                    } else {
                        lang.tr("Передача книг", "Book transfer")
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
                        .tr("Готово после перезапуска", "Ready after restart")
                        .to_string(),
                    Ok(()) => lang.tr("Готово", "Ready").to_string(),
                    Err(error) => {
                        let message = match error.as_str() {
                            "Invalid FolioWake address" => {
                                service_label(lang, "Invalid FolioWake address")
                            }
                            "FolioWake token requires HTTPS" => {
                                service_label(lang, "FolioWake token requires HTTPS")
                            }
                            "No address" => lang.tr("Введите адрес", "Enter address"),
                            _ => &error,
                        };
                        format!("{}: {message}", lang.tr("Не настроено", "Incomplete"))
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
                            lang.tr("Ищу сети…", "Scanning…").into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    } else if wifi.connected().is_none()
                        && wifi.target().is_some()
                        && !wifi.is_retrying()
                    {
                        push(
                            lang.tr("Подключаюсь к сети…", "Connecting…").into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    } else {
                        push(
                            lang.tr("Обновить список", "Scan again").into(),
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
                            lang.tr("Сети не найдены", "No networks found").into(),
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
                        lang.tr(
                            "Включите Wi-Fi для поиска сетей",
                            "Enable Wi-Fi to find networks",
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
                            lang.tr("Проверьте пароль и сигнал", "Check password and signal")
                                .into(),
                            DeviceRowKind::Info,
                            Row::None,
                        );
                    }
                }
                if (saved || !secured) && (!target || wifi.is_retrying()) {
                    let label = if target {
                        lang.tr("Повторить", "Retry")
                    } else {
                        lang.tr("Подключиться", "Connect")
                    };
                    push(label.into(), DeviceRowKind::Action, Row::Connect);
                }
                if secured {
                    push(
                        if saved {
                            lang.tr("Изменить пароль", "Change password")
                        } else {
                            lang.tr("Пароль", "Password")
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
                        lang.tr("Забыть сеть", "Forget this network").into(),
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

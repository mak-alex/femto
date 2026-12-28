//! Rows shown while choosing a network. No driver calls or credentials here.
use folioink_reader::ui::Language;

#[derive(Clone, Copy)]
pub(super) enum Connection<'a> {
    Off,
    Idle,
    Disconnected,
    Connecting(&'a str),
    Retrying(&'a str),
    Online(&'a str),
}
impl<'a> Connection<'a> {
    pub(super) fn target(self) -> Option<&'a str> {
        match self {
            Self::Off | Self::Idle | Self::Disconnected => None,
            Self::Connecting(name) | Self::Retrying(name) | Self::Online(name) => Some(name),
        }
    }
    pub(super) fn status(self, lang: Language) -> &'static str {
        match self {
            Self::Off => lang.tr3("Выключен", "Off", "Өшірулі"),
            Self::Idle => lang.tr3("В режиме ожидания", "Asleep", "Ұйқыда"),
            Self::Disconnected => lang.tr3("Нет подключения", "Disconnected", "Ажыратылған"),
            Self::Connecting(_) => lang.tr3("Подключение…", "Connecting…", "Қосылуда…"),
            Self::Retrying(_) => lang.tr3("Повторное подключение…", "Retrying…", "Қайта қосылуда…"),
            Self::Online(_) => lang.tr3("Подключено", "Connected", "Қосылды"),
        }
    }
}
pub(super) struct Network<'a> {
    pub ssid: &'a str,
    pub saved: bool,
    pub secured: bool,
    pub signal: Option<i8>,
}

pub(super) fn sorted<'a>(state: Connection<'a>, mut visible: Vec<Network<'a>>) -> Vec<Network<'a>> {
    let target = state.target();
    if let Some(ssid) = target
        && !visible.iter().any(|n| n.ssid == ssid)
    {
        // A quick reconnect to a remembered network can skip the scan.
        visible.push(Network {
            ssid,
            secured: true,
            saved: true,
            signal: None,
        });
    }
    visible.sort_unstable_by_key(|n| {
        (
            target != Some(n.ssid),
            !n.saved,
            std::cmp::Reverse(n.signal),
            n.ssid,
        )
    });
    visible
}
impl Network<'_> {
    pub(super) fn status(&self, state: Connection<'_>, lang: Language) -> String {
        let mut note = if state.target() == Some(self.ssid) {
            state.status(lang)
        } else if self.saved {
            lang.tr3("Сохранена", "Saved", "Сақталды")
        } else if self.secured {
            lang.tr3("Нужен пароль", "Password required", "Құпиясөз қажет")
        } else {
            lang.tr3("Открытая сеть", "Open network", "Ашық желі")
        }
        .to_string();
        if let Some(signal) = self.signal {
            note.push_str(" · ");
            note.push_str(if signal >= -60 {
                lang.tr3("Сильный сигнал", "Strong signal", "Сигнал күшті")
            } else if signal >= -75 {
                lang.tr3("Средний сигнал", "Fair signal", "Сигнал орташа")
            } else {
                lang.tr3("Слабый сигнал", "Weak signal", "Сигнал әлсіз")
            });
        }
        note
    }
}

pub(super) fn check_password(text: &str, lang: Language) -> Result<(), String> {
    // An empty string explicitly authorizes open networks in the driver. Never
    // let an empty submission in the password dialog select that mode.
    if !(8..=63).contains(&text.chars().count()) {
        return Err(lang
            .tr3(
                "Пароль от 8 до 63 знаков",
                "Enter 8 to 63 characters",
                "8–63 таңба енгізіңіз",
            )
            .into());
    }
    if !text.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Err(lang
            .tr3(
                "Только латиница, цифры и знаки",
                "Use printable ASCII characters",
                "Басылатын ASCII таңбаларын қолданыңыз",
            )
            .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn network(ssid: &str, saved: bool, signal: i8) -> Network<'_> {
        Network {
            ssid,
            saved,
            signal: Some(signal),
            secured: true,
        }
    }
    #[test]
    fn selection_and_saved_networks_sort_ahead_of_signal_strength() {
        let entries = vec![
            network("Strong", false, -30),
            network("Saved", true, -64),
            network("Weak", true, -88),
            network("MyNet", true, -90),
        ];
        let sorted = sorted(Connection::Connecting("MyNet"), entries);
        assert_eq!(
            sorted.iter().map(|n| n.ssid).collect::<Vec<_>>(),
            ["MyNet", "Saved", "Weak", "Strong"]
        );
        assert_eq!(
            sorted[0].status(Connection::Online("MyNet"), Language::Russian),
            "Подключено · Слабый сигнал"
        );
        assert!(
            sorted[1]
                .status(Connection::Disconnected, Language::Russian)
                .contains("Сохранена")
        );
        assert_eq!(
            sorted[3].status(Connection::Disconnected, Language::Russian),
            "Нужен пароль · Сильный сигнал"
        );
    }
    #[test]
    fn fast_reconnect_and_failed_attempts_retain_the_active_network() {
        let state = Connection::Retrying("Наша сеть");
        let entries = sorted(state, vec![]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].ssid, "Наша сеть");
        assert_eq!(
            entries[0].status(state, Language::Russian),
            "Повторное подключение…"
        );
        for state in [Connection::Off, Connection::Idle, Connection::Disconnected] {
            assert!(sorted(state, vec![]).is_empty());
        }
    }
    #[test]
    fn language_changes_the_network_menu_but_keeps_the_ssid() {
        let access = network("Дом", false, -67);
        assert_eq!(
            access.status(Connection::Online("Дом"), Language::English),
            "Connected · Fair signal"
        );
        assert_eq!(access.ssid, "Дом");
        assert_eq!(
            check_password("short", Language::English).unwrap_err(),
            "Enter 8 to 63 characters"
        );
    }
    #[test]
    fn password_validation_keeps_spaces_and_disallows_empty_and_unicode() {
        assert!(check_password("  3 ab~ ", Language::Russian).is_ok());
        assert!(check_password(&"a".repeat(63), Language::Russian).is_ok());
        for invalid in ["", "1234567", "01234567\t", "1234567ё", &"a".repeat(64)] {
            assert!(check_password(invalid, Language::Russian).is_err());
        }
    }
}

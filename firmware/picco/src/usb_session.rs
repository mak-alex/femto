//! Exit policy for the dedicated USB storage boot. No filesystem access.
use folioink_picco_board::battery::Power;
use std::time::Duration;

/// Codes 2 through 5 are also returned by folioink_msc_poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Outcome {
    Ejected = 2,
    Detached = 3,
    Timeout = 4,
    IoError = 5,
    StartFailed = 6,
    Manual = 7,
}

impl Outcome {
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            2 => Some(Self::Ejected),
            3 => Some(Self::Detached),
            4 => Some(Self::Timeout),
            5 => Some(Self::IoError),
            6 => Some(Self::StartFailed),
            7 => Some(Self::Manual),
            _ => None,
        }
    }

    /// An I/O failure may follow successful writes. Never resume files
    /// from the old catalog in that case, even if the cache still loads.
    pub fn card_may_have_changed(self) -> bool {
        matches!(
            self,
            Self::Ejected | Self::Detached | Self::Manual | Self::IoError
        )
    }
}

/// An empty catalog usually triggers a first scan. After an I/O error
/// leave it untouched until the user has checked the card.
pub fn auto_scan(outcome: Option<Outcome>, empty: bool) -> bool {
    outcome != Some(Outcome::IoError)
        && (empty || outcome.is_some_and(Outcome::card_may_have_changed))
}

#[derive(Default)]
pub struct Exit {
    powered: bool,
    on_battery: bool,
    released: bool,
    held_since: Option<Duration>,
}

impl Exit {
    /// Some boards don't deliver an unplug event on USB-OTG. Require an
    /// actual transition, then two *successful* consecutive battery samples.
    /// A NACK, a cable not yet inserted or a full battery is not an unplug.
    pub fn unplugged(&mut self, power: Option<Power>) -> bool {
        if matches!(
            power,
            Some(Power::External | Power::Charging | Power::Complete)
        ) {
            self.powered = true;
        }
        let previous = self.on_battery;
        self.on_battery = self.powered && power == Some(Power::Battery);
        previous && self.on_battery
    }

    /// Fallback for operating systems that unmount without sending a SCSI
    /// eject. Ignore a key held across boot or pressed while files are moving.
    pub fn manual(&mut self, elapsed: Duration, pressed: bool, busy: bool) -> bool {
        if !pressed || busy {
            self.released = !pressed;
            self.held_since = None;
            return false;
        }
        self.released
            && elapsed.saturating_sub(*self.held_since.get_or_insert(elapsed))
                >= Duration::from_secs(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounted_sessions_never_resume_old_paths() {
        for code in 0..=8 {
            let result = Outcome::from_code(code);
            assert_eq!(
                result.map(|v| v as i32),
                (2..=7).contains(&code).then_some(code)
            );
            assert_eq!(
                result.is_some_and(Outcome::card_may_have_changed),
                matches!(code, 2 | 3 | 5 | 7)
            );
            assert_eq!(auto_scan(result, false), matches!(code, 2 | 3 | 7));
            assert_eq!(auto_scan(result, true), code != 5);
        }
    }

    #[test]
    fn unplug_requires_power_then_two_uninterrupted_battery_samples() {
        let mut exit = Exit::default();
        for power in [
            Some(Power::Battery),
            Some(Power::Battery),
            Some(Power::Complete),
            Some(Power::Battery),
            None,
            Some(Power::Battery),
            Some(Power::Charging),
            Some(Power::External),
            Some(Power::Battery),
        ] {
            assert!(!exit.unplugged(power));
        }
        assert!(exit.unplugged(Some(Power::Battery)));
    }

    #[test]
    fn hold_cannot_span_boot_or_io() {
        let mut exit = Exit::default();
        let mut poll = |t, pressed, busy| exit.manual(Duration::from_millis(t), pressed, busy);
        assert!(!poll(0, true, false));
        assert!(!poll(3000, true, false));
        assert!(!poll(3010, false, false));
        assert!(!poll(3020, true, false));
        assert!(!poll(4010, true, true));
        assert!(!poll(9020, true, false));
        assert!(!poll(9030, false, false));
        assert!(!poll(9040, true, false));
        assert!(!poll(12039, true, false));
        assert!(poll(12040, true, false));
    }
}

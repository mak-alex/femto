//! A single navigation request can outlive the initial loading frame. It
//! carries no coordinates and is valid only in the saved startup orientation.
use super::{Event, ViewGate};
use std::sync::atomic::{AtomicU8, Ordering};

const OFF: u8 = 0;
const ARMED: u8 = 1;
const PENDING: u8 = 2;

#[derive(Default)]
pub struct StartupHome(AtomicU8);

impl StartupHome {
    pub fn arm(&self) {
        self.0.store(ARMED, Ordering::Release);
    }

    pub fn active(&self) -> bool {
        self.0.load(Ordering::Acquire) != OFF
    }

    pub fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire) == PENDING
    }

    /// A racing finish either takes this Home or lets it through the normal
    /// queue. All other inputs always obey the current view barrier.
    pub fn route(&self, view: &ViewGate, event: Event) -> Option<u64> {
        if matches!(event, Event::Home)
            && self
                .0
                .compare_exchange(ARMED, PENDING, Ordering::AcqRel, Ordering::Acquire)
                != Err(OFF)
        {
            return None;
        }
        view.touch()
    }

    pub fn finish(&self) -> bool {
        self.0.swap(OFF, Ordering::AcqRel) == PENDING
    }
}

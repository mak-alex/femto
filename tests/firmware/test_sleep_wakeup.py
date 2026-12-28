"""Exercise Picco deep sleep with the wake sources left by an idle tick."""
from pathlib import Path
import subprocess
import tempfile
import unittest

SRC = Path(__file__).resolve().parents[2] / "firmware/picco/src"
HARNESS = r'''
#![allow(dead_code, non_upper_case_globals, non_camel_case_types, unused_variables)]
extern crate self as log;
#[macro_export] macro_rules! error { ($($args:tt)*) => {}; }
mod power {
    use crate::sys;
    use std::time::Duration;
__POWER__
}
mod crash {
    use crate::sys;
    use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
__RECOVER__
}
mod sys {
    use std::{cell::Cell, panic::panic_any};
    pub const esp_sleep_source_t_ESP_SLEEP_WAKEUP_ALL: u32 = 1;
    pub const esp_sleep_ext1_wakeup_mode_t_ESP_EXT1_WAKEUP_ANY_LOW: u32 = 2;
    pub const esp_sleep_pd_domain_t_ESP_PD_DOMAIN_RTC_PERIPH: u32 = 3;
    pub const esp_sleep_pd_option_t_ESP_PD_OPTION_ON: u32 = 4;
    pub const gpio_mode_t_GPIO_MODE_OUTPUT: u32 = 5;
    pub struct esp_pm_config_t { pub max_freq_mhz: i32, pub min_freq_mhz: i32, pub light_sleep_enable: bool }
    thread_local! {
        pub static FAULT: Cell<&'static str> = Cell::new("");
        static AUTO: Cell<bool> = Cell::new(true);
        static GPIO: Cell<bool> = Cell::new(true);
        static TIMER: Cell<Option<u64>> = Cell::new(Some(10_000));
        static EXT1: Cell<u64> = Cell::new(0);
    }
    pub unsafe fn esp_pm_configure(ptr: *const std::ffi::c_void) -> i32 {
        if FAULT.get() == "pm" { return -1 }
        AUTO.set(unsafe { (*ptr.cast::<esp_pm_config_t>()).light_sleep_enable });
        0
    }
    pub unsafe fn esp_sleep_disable_wakeup_source(source: u32) -> i32 {
        assert!(!AUTO.get(), "the idle hook could still rearm its timer");
        assert_eq!(source, esp_sleep_source_t_ESP_SLEEP_WAKEUP_ALL);
        if FAULT.get() == "clear" { return -1 }
        GPIO.set(false);
        TIMER.set(None);
        EXT1.set(0);
        0
    }
    pub unsafe fn esp_sleep_enable_timer_wakeup(us: u64) -> i32 { TIMER.set(Some(us)); 0 }
    pub unsafe fn esp_sleep_enable_ext1_wakeup(pins: u64, mode: u32) -> i32 {
        assert_eq!(mode, esp_sleep_ext1_wakeup_mode_t_ESP_EXT1_WAKEUP_ANY_LOW);
        EXT1.set(pins);
        0
    }
    pub unsafe fn esp_sleep_pd_config(_: u32, _: u32) -> i32 { 0 }
    pub unsafe fn rtc_gpio_pulldown_dis(_: i32) -> i32 { 0 }
    pub unsafe fn rtc_gpio_pullup_en(_: i32) -> i32 { 0 }
    pub unsafe fn gpio_hold_dis(_: i32) -> i32 { 0 }
    pub unsafe fn gpio_hold_en(_: i32) -> i32 { 0 }
    pub unsafe fn gpio_set_level(_: i32, _: u32) -> i32 { 0 }
    pub unsafe fn gpio_set_direction(_: i32, _: u32) -> i32 { 0 }
    pub unsafe fn esp_sleep_config_gpio_isolate() {}
    pub unsafe fn gpio_deep_sleep_hold_en() {}
    #[derive(Debug, PartialEq)]
    pub enum Exit { Sleep(u64, Option<u64>, bool), Restart }
    pub unsafe fn esp_deep_sleep_start() -> ! {
        panic_any(Exit::Sleep(EXT1.get(), TIMER.get(), GPIO.get()))
    }
    pub unsafe fn esp_restart() -> ! { panic_any(Exit::Restart) }
}
use sys::Exit::{self, Restart, Sleep};
// Both SDK exits are diverging calls. Catch only those exits, never a failed assertion.
fn exit(action: fn()) -> Exit {
    let panic = std::panic::catch_unwind(action).unwrap_err();
    *panic.downcast::<Exit>().unwrap_or_else(|other| std::panic::resume_unwind(other))
}
#[test]
fn button_and_idle_sleep_wake_only_from_gpio2() {
    assert_eq!(exit(|| power::enter(None)), Sleep(1 << 2, None, false));
}
#[test]
fn diagnostic_sleep_keeps_the_requested_timer() {
    assert_eq!(exit(|| power::enter(Some(std::time::Duration::from_secs(20)))),
               Sleep(1 << 2, Some(20_000_000), false));
}
#[test]
fn repeated_crash_sleeps_without_a_timer_or_a_pm_lock() {
    for expected in [Restart, Restart, Sleep(1 << 2, None, false)] {
        assert_eq!(exit(|| crash::recover("test")), expected);
    }
}
#[test]
fn never_enter_with_uncontrolled_wake_sources() {
    for fault in ["pm", "clear"] {
        sys::FAULT.set(fault);
        assert_eq!(exit(|| power::enter(None)), Restart);
    }
}
'''


class SleepWakeupTests(unittest.TestCase):
    def test_production_deep_sleep(self):
        power = (SRC / "power.rs").read_text()
        power = (power[power.index("fn check("):power.index("pub fn release_holds")] +
                 power[power.index("fn hold("):power.index("/// Keeps the processor")])
        crash = (SRC / "crash.rs").read_text()
        recover = crash[crash.index("static MARK:"):crash.index("/// Records a stop")]
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "sleep.rs"
            source.write_text(HARNESS.replace("__POWER__", power).replace("__RECOVER__", recover))
            binary = source.with_suffix("")
            subprocess.run(["rustc", "--edition=2024", "--test", str(source), "-o", str(binary)],
                           check=True, timeout=60)
            subprocess.run([str(binary)], check=True, timeout=10)

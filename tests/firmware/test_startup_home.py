"""Exercise Picco startup handoff across both full-screen refreshes."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "firmware/picco/src"
HARNESS = r'''
#![allow(dead_code)]
#[path="__GATE__"] mod input;
use input::{Turn, ViewGate};
#[derive(Clone, Copy, Debug, PartialEq)]
enum Event { Home, Tap, Power, Button(Turn), EdgeBack, Brightness(i8) }
#[path="__HOME__"] mod startup_home;
use startup_home::StartupHome;

#[test]
fn the_loading_frame_and_first_page_cannot_eat_home() {
    // Capture starts paused in the saved orientation. Both the loading
    // frame and the first page then pause and resume the display.
    for at in 0..=4 {
        let startup = StartupHome::default();
        let mut view = ViewGate::default();
        assert!(view.change(1, true));
        startup.arm();
        for step in 0..=4 {
            if step > 0 { assert!(view.change(1 + step, step % 2 == 1)); }
            if at == step {
                assert_eq!(startup.route(&view, Event::Home), None, "queued as cancellation");
            }
            assert_eq!(startup.pending(), step >= at, "lost Home at boundary {at}");
        }
        assert!(startup.finish());
        assert!(!startup.finish());
        assert!(!startup.active());
        assert_eq!(startup.route(&view, Event::Home), Some(5));
    }
}

#[test]
fn only_home_survives_and_multiple_swipes_collapse_to_one() {
    for paused in [false, true] {
        let startup = StartupHome::default();
        let mut view = ViewGate::default();
        assert_eq!(startup.route(&view, Event::Home), Some(0));
        assert!(view.change(1, paused));
        startup.arm();
        for event in [Event::Tap, Event::Power, Event::Button(Turn::Next), Event::EdgeBack,
                      Event::Brightness(1)] {
            assert_eq!(startup.route(&view, event), view.touch());
        }
        assert!(!startup.finish());
    }
    let startup = StartupHome::default();
    let view = ViewGate::default();
    startup.arm();
    for _ in 0..3 { assert_eq!(startup.route(&view, Event::Home), None); }
    assert_eq!(startup.route(&view, Event::Tap), Some(0));
    assert!(startup.finish());
    assert!(!startup.finish());
}

#[test]
fn a_release_racing_the_first_page_is_delivered_exactly_once() {
    let startup = StartupHome::default();
    startup.arm();
    std::thread::scope(|threads| {
        let input = threads.spawn(|| startup.route(&ViewGate::default(), Event::Home));
        let delivered_at_startup = startup.finish();
        let delivered_by_queue = input.join().unwrap().is_some();
        assert_ne!(delivered_at_startup, delivered_by_queue);
        assert!(!startup.pending());
    });
}
'''


class StartupHomeTests(unittest.TestCase):
    def test_loading_input_dispatch(self):
        harness = (HARNESS.replace("__GATE__", str(ROOT / "crates/folioink-picco/src/input.rs"))
                   .replace("__HOME__", str(SRC / "startup_home.rs")))
        with tempfile.TemporaryDirectory() as tmp:
            test = Path(tmp) / "startup.rs"
            test.write_text(harness)
            binary = test.with_suffix("")
            subprocess.run(["rustc", "--edition=2024", "--test", str(test), "-o", str(binary)],
                           check=True, timeout=60)
            subprocess.run([str(binary)], check=True, timeout=10)

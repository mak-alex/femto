"""Run the device's USB status encoder against a simulated IDF TX ring."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from test_console_host import ConsoleHostTests as _Host

ROOT = Path(__file__).resolve().parents[2]
EXCHANGE = _Host.exchange
del _Host

HARNESS = r"""
use std::time::Duration;
mod sys {
    pub unsafe fn esp_timer_get_time() -> i64 { 3000 }
    pub unsafe fn usb_serial_jtag_is_connected() -> bool { true }
    pub unsafe fn usb_serial_jtag_write_bytes(data: *const core::ffi::c_void, n: usize, ticks: u32) -> i32 {
        let bytes = std::slice::from_raw_parts(data.cast::<u8>(), n);
        assert!(n <= 1024);
        let text = std::str::from_utf8(bytes).unwrap();
        if text.contains("USB status:") {
            assert!(ticks <= 5);
            assert!(text.contains("USB library:"));
            assert!(text.contains("FB2 background:"));
            assert!(text.contains("Heap usb status psram:"));
            assert!(text.ends_with("menu=false\r\n"));
        } else {
            assert_eq!(ticks, 0);
            assert!(text.contains("Page 2/86:"));
        }
        print!("{text}");
        n as i32
    }
}
fn heap_lines(stage: &str, mut line: impl FnMut(std::fmt::Arguments<'_>)) {
    line(format_args!("Stack {stage}: minimum_free=51700"));
    line(format_args!("Heap {stage} internal: free=132000 largest=90112 minimum=131200"));
    line(format_args!("Heap {stage} psram: free=4320000 largest=3312000 minimum=3030000"));
}
struct Console { enabled: bool }
impl Console {
    __METHODS__
}
fn main() {
    let console = Console { enabled: true };
    console.timing(format_args!("Page 2/86: input 1 ms"));
    console.status(1, 86, false, (395, 5, Duration::from_millis(248687), false),
                   Some((7425, 54618898, Duration::from_millis(13))));
}
"""


class ConsoleReportTests(unittest.TestCase):
    exchange = EXCHANGE

    def test_atomic_report_and_timings_parse_after_status_and_choose(self):
        source = (ROOT / 'firmware/picco/src/console.rs').read_text()
        start = source.index('    pub fn timing(')
        end = source.index('    pub fn poll(', start)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'reports.rs'
            path.write_text(HARNESS.replace('__METHODS__', source[start:end]))
            subprocess.run(['rustc', '--edition=2021', str(path), '-o', str(path.with_suffix(''))],
                           check=True, timeout=60)
            packet = subprocess.check_output([str(path.with_suffix(''))], timeout=10)
        for command in [('status',), ('choose', 'Ересь Хоруса')]:
            code, output, logs = self.exchange(packet, command=command)
            self.assertEqual(code, 0, logs)
            result = json.loads(output)
            self.assertEqual((result['page'], result['pages'], result['menu']), (1, 86, False))
            self.assertEqual(result['library'], dict(books=395, hits=5, ms=248687, scanning=False))
            self.assertEqual(result['memory_bytes']['stack_minimum_free'], 51700)
            self.assertEqual(result['memory_bytes']['internal']['free'], 132000)
            self.assertEqual(result['memory_bytes']['psram']['largest'], 3312000)
            self.assertIn('FB2 background: 7425/54618898 bytes in 13 ms', logs)
            self.assertIn('Page 2/86: input 1 ms', logs)

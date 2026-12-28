"""Exercise the ESP32-S3 console installation with inherited ROM interrupts."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]

HARNESS = r"""
const CHUNK_BYTES: u32 = 2048;
mod sys {
    #![allow(non_camel_case_types)]
    pub const ESP_OK: i32 = 0;
    #[allow(non_upper_case_globals)]
    pub const esp_reset_reason_t_ESP_RST_INT_WDT: u32 = 5;
    pub static mut RESET: u32 = 0;
    pub unsafe fn esp_reset_reason() -> u32 { RESET }
    pub static mut ENABLE: u32 = 0;
    pub static mut INSTALLED: bool = false;
    pub struct usb_serial_jtag_driver_config_t {pub tx_buffer_size: u32, pub rx_buffer_size: u32}
    pub unsafe fn usb_serial_jtag_is_driver_installed() -> bool { INSTALLED }
    pub unsafe fn usb_serial_jtag_driver_install(config: &mut usb_serial_jtag_driver_config_t) -> i32 {
        assert!(config.tx_buffer_size > 0 && config.rx_buffer_size >= 64);
        // IDF 5.5.2 enables RX by OR-ing the bit into the existing mask.
        ENABLE |= 4;
        let active = ENABLE;
        assert_eq!(active, 4, "unhandled interrupt at ISR registration");
        ESP_OK
    }
}
fn open() -> bool {
    __INSTALL__
    driver_ready
}
fn main() {
    unsafe {
        for inherited in [0x204, 0x200, 0x0, 0x0c, 0xfff] {
            sys::ENABLE = inherited;
            assert!(open());
        }
        sys::INSTALLED = true;
        sys::ENABLE = 0x0c;
        assert!(open());
        let active = sys::ENABLE;
        assert_eq!(active, 0x0c, "installed driver's TX and RX must stay enabled");
        sys::INSTALLED = false;
        sys::RESET = sys::esp_reset_reason_t_ESP_RST_INT_WDT;
        assert!(!open(), "a watchdog restart should skip the optional USB console");
    }
}
"""


class ConsoleInterruptTests(unittest.TestCase):
    def test_install_masks_boot_interrupts_without_disturbing_live_driver(self):
        source = (ROOT / "firmware/picco/src/console.rs").read_text()
        start = source.index("let driver_ready = unsafe")
        end = source.index("};\n        // ESP-IDF", start) + 2
        install = source[start:end].replace("0x6003_8010 as *mut u32", "&raw mut sys::ENABLE")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "usb.rs"
            binary = path.with_suffix("")
            path.write_text(HARNESS.replace("__INSTALL__", install))
            subprocess.run(["rustc", "--edition=2021", str(path), "-o", str(binary)],
                           check=True, timeout=60)
            subprocess.run([str(binary)], check=True, timeout=10)

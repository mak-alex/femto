"""Exercise the host console over a pseudo-terminal without a device."""
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import unittest
import zlib

ROOT = Path(__file__).resolve().parents[2]


class ConsoleHostTests(unittest.TestCase):
    def exchange(self, response, expected=1, command=("next",), partial=False):
        master, slave = os.openpty()
        try:
            with subprocess.Popen(
                [sys.executable, str(ROOT / "scripts/picco-console.py"),
                 "--port", os.ttyname(slave), "--expect-page", str(expected),
                 "--timeout", "3" if partial else "2", *command], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                text=True,
            ) as process:
                self.assertTrue(select.select([master], [], [], 2)[0])
                commands = bytearray()
                expected_bytes = f"folioink {' '.join(command)}\n".encode()
                if command not in (("card",), ("status",), ("storage",)):
                    expected_bytes += b"folioink status\n"
                while commands.count(b"\n") < expected_bytes.count(b"\n"):
                    self.assertTrue(select.select([master], [], [], 2)[0])
                    commands.extend(os.read(master, 1024))
                self.assertEqual(commands, expected_bytes)
                if partial:
                    os.write(master, b"I (1) folioink: Stack usb status: minimum_free=20100\nUSB statu")
                    self.assertTrue(select.select([master], [], [], 2)[0])
                    self.assertEqual(os.read(master, 1024), b"folioink status\n")
                os.write(master, response)
                stdout, stderr = process.communicate(timeout=4)
                return process.returncode, stdout, stderr
        finally:
            os.close(master)
            os.close(slave)

    def test_status_and_memory_are_parsed_after_navigation(self):
        code, output, error = self.exchange(
            b"I (1) folioink: Stack usb status: minimum_free=28000\r\n"
            b"I (1) folioink: Heap usb status psram: free=7900000 largest=7800000 minimum=7500000\r\n"
            b"I (1) folioink: USB status: page=1 pages=4 menu=false\r\n")
        self.assertEqual(code, 0, error)
        status = json.loads(output)
        self.assertEqual((status["page"], status["menu"]), (1, False))
        self.assertEqual(status["memory_bytes"]["stack_minimum_free"], 28000)
        self.assertEqual(status["memory_bytes"]["psram"]["free"], 7900000)

    def test_device_library_timings_and_cache_hits(self):
        code, output, error = self.exchange(
            b"I (1) folioink: USB library: books=19 hits=17 ms=41 scanning=false\r\n"
            b"I (1) folioink: USB status: page=1 pages=4 menu=true\r\n")
        self.assertEqual(code, 0, error)
        self.assertEqual(json.loads(output)["library"],
                         dict(books=19, hits=17, ms=41, scanning=False))

    def test_card_decodes_utf8_and_rejects_incomplete_inventory(self):
        report = dict(folders={"Сага о копье": 92}, opub=92, samples=[], errors=0, truncated=False)
        data = json.dumps(report, ensure_ascii=False).encode()
        lines = (f"USB card: begin {len(data)} {zlib.crc32(data):08x}\n"
                 f"USB card: {data[:20].hex()}\n"
                 f"USB card: {data[20:72].hex()}\n"
                 f"USB card: {data[72:].hex()}\nUSB card: end\n").encode()
        code, output, error = self.exchange(lines, command=("card",))
        self.assertEqual(code, 0, error)
        self.assertEqual(json.loads(output), report)
        code, _, error = self.exchange(lines.replace(data[:20].hex().encode(), b"fe"),
                                       command=("card",))
        self.assertNotEqual(code, 0)
        self.assertIn("incomplete card inventory", error)

    def test_choose_russian_label(self):
        code, _, error = self.exchange(b"USB status: page=1 pages=4 menu=true\n",
                                       command=("choose", "Ересь Хоруса"))
        self.assertEqual(code, 0, error)

    def test_drag_preserves_view_coordinates(self):
        code, _, error = self.exchange(b"USB status: page=1 pages=4 menu=true\n",
                                       command=("drag", "240", "791", "244", "621"))
        self.assertEqual(code, 0, error)

    def test_storage_waits_for_handoff_and_propagates_failures(self):
        code, output, error = self.exchange(b"USB storage: ready\r\n", command=("storage",))
        self.assertEqual(code, 0, error)
        self.assertEqual(json.loads(output), dict(storage="restarting"))
        code, _, error = self.exchange(b"USB storage: error busy\r\n", command=("storage",))
        self.assertNotEqual(code, 0)
        self.assertIn("busy", error)

    def test_partial_reply_retries_only_status_without_repeating_turn(self):
        code, output, error = self.exchange(b"USB status: page=1 pages=4 menu=false\n",
                                            partial=True)
        self.assertEqual(code, 0, error)
        self.assertEqual(json.loads(output)["page"], 1)

    def test_unexpected_page_fails(self):
        code, _, _ = self.exchange(b"USB status: page=0 pages=4 menu=false\n")
        self.assertEqual(code, 1)

    def test_overlong_output_is_rejected(self):
        code, _, error = self.exchange(b"x" * 4097)
        self.assertNotEqual(code, 0)
        self.assertIn("USB line exceeds 4096 bytes", error)

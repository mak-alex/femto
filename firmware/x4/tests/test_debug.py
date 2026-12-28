"""Synthetic X4 diagnostic sessions. No physical serial device is opened."""
import contextlib
import io
import os
from pathlib import Path
import runpy
import socket
import struct
import tempfile
import threading
import time
import unittest
from unittest.mock import Mock, call, patch
import zlib

DEBUG = runpy.run_path(str(Path(__file__).resolve().parents[3] / "scripts/x4-debug"))
Port = DEBUG["Port"]
FRAME = bytes(range(240)) * 200


def packet(data=FRAME):
    rows = [b"FI4 D " + data[i:i + 60].hex().encode() + b"\r\n" for i in range(0, len(data), 60)]
    return b"FI4 BEGIN 480 800\r\n" + b"".join(rows) + b"FI4 END %08x\r\n" % zlib.crc32(data)


class Debug(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dest = Path(temp.name) / "frame.pbm"

    def session(self, actions, replies, *, timings=True):
        client, device = socket.socketpair()
        self.addCleanup(client.close)
        self.addCleanup(device.close)
        endpoint = Port.__new__(Port)
        endpoint.fd = client.fileno()
        endpoint.pending = bytearray()
        endpoint.timeout = 2
        client.setblocking(False)
        device.settimeout(2)
        received = []

        def serve():
            with device.makefile("rb") as stream:
                for reply in replies:
                    received.append(stream.readline())
                    if reply is None:
                        device.close()
                        return
                    for block in (reply[:5], reply[5:]):
                        while block:
                            block = block[os.write(device.fileno(), block):]

        worker = threading.Thread(target=serve)
        worker.start()
        out, err = io.StringIO(), io.StringIO()
        try:
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                DEBUG["run"](endpoint, DEBUG["steps"](actions), timings)
        finally:
            worker.join(3)
            self.assertFalse(worker.is_alive())
        return received, out.getvalue(), err.getvalue()

    def test_scenario_strips_logs_and_preserves_pbm_polarity(self):
        timings = (b"unrelated log\nI (2) x4-display: fast 301 ms\nI (2) x4-display: fast 5 ms private\n"
                   b"\x1b[0;32mI (3) x4-perf: reader_ms=9 eink_ms=303 stack_min_bytes=1010 "
                   b"heap_free_bytes=50000\x1b[0m\r\n")
        received, out, err = self.session(["OK", "6", "frame=" + str(self.dest)], [
            b"FI4 OK PONG\n", timings + b"FI4 OK KEY 5\r\n", b"FI4 OK KEY 6\n", packet()])
        self.assertEqual(received, [b"FI4 PING\n", b"FI4 KEY 5\n", b"FI4 KEY 6\n", b"FI4 FRAME\n"])
        self.assertEqual(out, "OK PONG\nOK KEY 5\nOK KEY 6\nOK FRAME\n")
        self.assertEqual(err, "x4-display: fast 301 ms\nx4-perf: reader_ms=9 eink_ms=303 "
                              "stack_min_bytes=1010 heap_free_bytes=50000\n")
        self.assertEqual(self.dest.read_bytes(), b"P4\n480 800\n" + bytes(b ^ 255 for b in FRAME))
        self.assertEqual(self.dest.stat().st_mode & 0o077, 0)
        with self.assertRaises(ValueError):
            DEBUG["steps"](["frame=" + str(self.dest)])

    def test_settings_is_a_virtual_key_only(self):
        replies = [b"FI4 OK PONG\n"] + [b"FI4 OK KEY 7\n"] * 3
        received, _, _ = self.session(["settings", "7", "power"], replies)
        self.assertEqual(received, [b"FI4 PING\n"] + [b"FI4 KEY 7\n"] * 3)
        for token in ("sleep", "wake", "shutdown", "8", "9", "10"):
            with self.assertRaises(ValueError):
                DEBUG["steps"]([token])
            with self.assertRaises(ValueError):
                Port.__new__(Port).command(b"KEY " + token.encode())

    def test_png(self):
        path = self.dest.with_suffix(".png")
        self.session(["frame=" + str(path)], [b"FI4 OK PONG\n", packet()])
        png = path.read_bytes()
        self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual(struct.unpack_from(">IIBB", png, 16), (480, 800, 1, 0))
        length, = struct.unpack_from(">I", png, 33)
        raw = zlib.decompress(png[41:41+length])
        self.assertEqual(raw, b"".join(b"\0" + FRAME[i:i+60] for i in range(0, len(FRAME), 60)))

    def test_only_numeric_panel_phases_with_timings(self):
        line = b"x4-panel: bytes=96000 transfer_us=81636 refresh_us=376327 powerdown_us=117426"
        messages = (b"I (5) " + line + b" private\n" + line + b"9ABC\n"
                    + line.replace(b"96000", b"1234567890") + b"\n"
                    + line.replace(b"81636", b"secret") + b"\n"
                    + b"\x1b[0;32mI (7) " + line + b"\x1b[0m\r\nFI4 OK KEY 1\n")
        for timings in (False, True):
            _, out, err = self.session(["left"], [b"FI4 OK PONG\n", messages], timings=timings)
            self.assertEqual(out, "OK PONG\nOK KEY 1\n")
            self.assertEqual(err, line.decode("ascii") + "\n" if timings else "")

    def test_direction_pairs_report_both_separate_and_combined_timings(self):
        first = b"x4-perf: reader_ms=2 eink_ms=802 stack_min_bytes=5000 heap_free_bytes=54000\n"
        second = b"x4-perf: reader_ms=3 eink_ms=810 stack_min_bytes=4980 heap_free_bytes=54000\n"
        combined = (b"x4-panel: bytes=32768 transfer_us=30281 refresh_us=750170 powerdown_us=117426\n"
                    b"x4-perf: reader_ms=3 eink_ms=900 stack_min_bytes=4980 heap_free_bytes=54000\n")
        for timings in (False, True):
            received, out, err = self.session(["pair=down", "pair=down", "pair=UP"], [
                b"FI4 OK PONG\n", first + second + b"FI4 OK PAIR 4\r\n",
                combined + b"FI4 OK PAIR 4\n", combined + b"FI4 OK PAIR 3\n"], timings=timings)
            self.assertEqual(received, [b"FI4 PING\n", b"FI4 PAIR 4\n", b"FI4 PAIR 4\n", b"FI4 PAIR 3\n"])
            self.assertEqual(out, "OK PONG\nOK PAIR 4\nOK PAIR 4\nOK PAIR 3\n")
            self.assertEqual(err, (first + second + combined * 2).decode() if timings else "")

    def test_pair_only_accepts_directions_and_never_replays(self):
        self.assertEqual(DEBUG["steps"](["pair=left", "pair=right", "pair=3", "pair=4"]),
                         [b"PAIR 1", b"PAIR 2", b"PAIR 3", b"PAIR 4"])
        for value in ("", "ok", "back", "settings", "power", "0", "5", "6", "7", "8", "04", "4\nKEY 5"):
            with self.assertRaises(ValueError):
                DEBUG["steps"](["pair=" + value])
            with self.assertRaises(ValueError):
                Port.__new__(Port).command(b"PAIR " + value.encode())
        for reply, error in [(b"ERR PAIR", "navigation menu"), (b"ERR DISPLAY", "display"),
                             (b"OK KEY 2", "unexpected"), (b"OK PAIR 3", "unexpected"),
                             (TimeoutError("timeout"), "timeout")]:
            port = Mock(spec=Port)
            port.reply.side_effect = [b"OK PONG", reply]
            with contextlib.redirect_stdout(io.StringIO()), \
                    self.assertRaisesRegex((ValueError, TimeoutError), error):
                DEBUG["run"](port, DEBUG["steps"](["pair=right", "ok"]), True)
            self.assertEqual(port.command.call_args_list, [call(b"PING"), call(b"PAIR 2")])

    def test_reject_bad_input_and_responses_before_save(self):
        for action in ("0", "8", "ping\nKEY 5", "ok 5", "frame=photo.jpg"):
            with self.assertRaises(ValueError):
                DEBUG["steps"]([action])
        for reply in (packet()[:-10]+b"ffffffff\r\n", packet(FRAME[:-60]), b"FI4 BEGIN 800 480\n",
                      b"FI4 BEGIN 480 800\nFI4 D 0f\n", b"x"*1100+b"\n"):
            with self.assertRaises(ValueError):
                self.session(["frame=" + str(self.dest)], [b"FI4 OK PONG\n", reply])
            self.assertFalse(self.dest.exists())
        with self.assertRaises(ValueError):
            self.session(["back"], [b"FI4 OK PONG\n", b"FI4 OK KEY 5\n"])
        with self.assertRaises(OSError):
            self.session(["ping"], [None])

    def test_timeout_and_wrong_device(self):
        port = Port.__new__(Port)
        port.deadline = time.monotonic() - 1
        with self.assertRaises(TimeoutError):
            port.reply()
        with self.assertRaises(ValueError):
            DEBUG["check_port"](os.stat(__file__))
        with patch.object(Path, "exists", return_value=True), \
                patch.object(Path, "read_text", side_effect=["303a", "0001"]), \
                patch("sys.platform", "linux"), self.assertRaises(ValueError):
            DEBUG["check_port"](os.stat(os.devnull))


if __name__ == "__main__":
    unittest.main()

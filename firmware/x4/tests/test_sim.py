"""Run the Rust reader through x4-sim. No real card, display or USB required."""
from pathlib import Path
import subprocess
import tempfile
import unittest

SIMULATOR = Path(__file__).resolve().parents[3] / "scripts/x4-sim"


class Simulation(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.work = Path(temp.name)
        self.card = self.work / "card"
        self.library = self.card / "folioink/books"
        self.library.mkdir(parents=True)
        self.book = self.library / "Morning.txt"
        self.book.write_text("".join(f"Paragraph {n} under the lake.\n" for n in range(500)))
        (self.library.parent / "settings.bin").write_bytes(b"original")
        (self.card / "linked.txt").symlink_to(self.book)

    def capture(self, *args, status=0):
        result = subprocess.run([SIMULATOR, "--card", self.card, *args], capture_output=True, timeout=90)
        self.assertEqual(result.returncode, status, result.stderr.decode())
        self.assertFalse(result.stdout)

    def test_turn_and_return_on_a_disposable_card(self):
        before = {p.relative_to(self.card): p.read_bytes() if p.is_file() else None
                  for p in self.card.rglob("*")}
        out = self.work / "frames"
        self.capture("--out", out, "--keys", "ok", "right", "left", "6", "back", "5")
        frames = [p.read_bytes() for p in sorted(out.glob("*.png"))]
        self.assertEqual(len(frames), 7)
        self.assertNotEqual(frames[0], frames[1])  # OK opens the book
        self.assertNotEqual(frames[1], frames[2])  # next page
        self.assertEqual(frames[1], frames[3])     # previous page
        self.assertNotEqual(frames[4], frames[5])  # Back opens Sections
        self.assertNotEqual(frames[5], frames[6])  # OK enters Games
        again = self.work / "again.png"
        self.capture("--frame", again)
        self.assertEqual(again.read_bytes(), frames[0])
        after = {p.relative_to(self.card): p.read_bytes() if p.is_file() else None
                 for p in self.card.rglob("*")}
        self.assertEqual(before, after)

    def test_settings_shortcut_and_menu_open_the_same_screen(self):
        out = self.work / "frames"
        self.capture("--out", out, "--keys", "settings", "back", "power", "back",
                     "7", "back", "back", "down", "down", "ok")
        frames = [p.read_bytes() for p in sorted(out.glob("*.png"))]
        self.assertNotEqual(frames[0], frames[1])
        for index in (3, 5, 10):
            self.assertEqual(frames[1], frames[index])

    def test_sleep_resumes_and_shutdown_restarts(self):
        out = self.work / "frames"
        self.capture("--out", out, "--keys", "ok", "right", "sleep", "right",
                     "wake", "shutdown", "settings", "wake", "ok")
        frames = [p.read_bytes() for p in sorted(out.glob("*.png"))]
        self.assertNotEqual(frames[2], frames[3])  # sleep screen
        self.assertEqual(frames[3], frames[4])     # arrows ignored
        self.assertEqual(frames[2], frames[5])     # resume
        self.assertNotEqual(frames[3], frames[6])  # shutdown screen
        self.assertEqual(frames[6], frames[7])     # settings ignored
        self.assertNotEqual(frames[5], frames[8])  # fresh start
        self.assertEqual(frames[2], frames[9])     # saved page

    def test_source_and_existing_outputs_protected(self):
        target = self.work / "existing.pbm"
        target.write_bytes(b"original")
        self.capture("--frame", target, status=1)
        self.assertEqual(target.read_bytes(), b"original")
        self.capture("--out", self.card / "captures", status=2)
        self.assertFalse((self.card / "captures").exists())


if __name__ == "__main__":
    unittest.main()

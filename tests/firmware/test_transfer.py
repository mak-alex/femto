"""Run the production Picco upload handler against in-memory browser requests."""

from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class TransferTests(unittest.TestCase):
    def test_transfer(self):
        source = ROOT / "firmware/picco/src/transfer.rs"
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / "transfer"
            subprocess.run(
                ["rustc", "--edition=2024", "--test", str(source), "-o", str(binary)],
                check=True, timeout=60,
            )
            subprocess.run([str(binary)], check=True, timeout=20)

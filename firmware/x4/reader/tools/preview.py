"""Capture the actual X4 frame in every locale. Needs Cargo and ImageMagick 7."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
subprocess.run(
    ["cargo", "+stable", "run", "--locked", "--offline", "--example", "preview"],
    cwd=root,
    check=True,
)
for pbm in (root / "target/preview").glob("*.pbm"):
    subprocess.run(["magick", str(pbm), "-strip", str(pbm.with_suffix(".png"))], check=True)

#!/usr/bin/env python3
"""Build a FAT-friendly FB2.ZIP tree. All sources are opened read-only.

cargo +stable build --release --locked --bin folioink
scripts/prepare-fb2-collection.py [~/Documents ~/Downloads]
The sibling .json report stays off the card. Use --verify to recheck a build.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

MAX_FB2 = 128 * 1024 * 1024  # FolioInk's per-book uncompressed limit
MAX_PATH = 236  # UTF-8 bytes, leaving room for /sdcard/books/ and NUL
SUFFIX = ".fb2.zip"


def checksum(stream):
    return hashlib.file_digest(stream, "sha256").hexdigest()


def digest(path):
    with path.open("rb") as stream:
        return checksum(stream)


def fat_name(name):
    name = re.sub(r'[<>:"/\\|?*\x00-\x1f]+', " - ", name)
    name = " ".join(name.split()).strip(". ")
    if not name:
        raise ValueError("empty FAT filename")
    if re.fullmatch(r"(?i:con|aux|prn|nul|com\d|lpt\d)(?:\..*)?", name):
        name = "_" + name
    return name


def destination(folder, stem, sha, used):
    folder = Path(*(fat_name(s) for s in folder.parts))
    stem = fat_name(stem)
    for tag in ("", " " + sha[:12]):
        suffix = tag + SUFFIX
        available = MAX_PATH - len(str(folder / suffix).encode())
        if available < 20:
            raise ValueError(f"path too long: {folder}")
        name = stem
        if len(name.encode()) > available:
            # Preserve numbering, byline and year. The full original name is
            # also retained inside the archive and in the report.
            year = re.search(r"-\d{4}$", stem)
            tail = "…" + (year.group() if year else "")
            name = stem.encode()[:available - len(tail.encode())].decode("utf-8", "ignore") + tail
        relative = folder / (name + suffix)
        key = str(relative).casefold()
        if key not in used:
            used.add(key)
            return relative
    raise ValueError(f"duplicate FAT path: {relative}")


def loose_name(relative):
    folders = list(relative.parts[:-1])
    # The source tree uses shelf/world/[Книги]/[cycle]/series/volume.
    if folders[:1] == ["Подземелья и Драконы"]:
        folders.pop(0)
    if folders:
        folders[0] = re.sub(r" \([A-Za-z ]+\)$", "", folders[0])
    folders = [s for s in folders if s != "Книги"]
    stem = re.sub(r"^(\d{2})-(?=\D)", r"\1.", relative.stem.strip())
    return Path(*folders), stem.rstrip("- ")


def archive_name(archive, member, series):
    # Only the title is needed here. The reader handles the full metadata.
    with archive.open(member) as stream:
        xml = ET.XMLPullParser(events=["end"])
        for _ in range(64):
            data = stream.read(8192)
            if not data:
                break
            xml.feed(data)
            for _, node in xml.read_events():
                if node.tag.split("}")[-1] == "book-title":
                    title = " ".join("".join(node.itertext()).split())
                    match = re.fullmatch(r"(.+?)[:. ]+Омнибус(?:\. Том (\d+|[IVX]+))?", title, re.I)
                    if match:
                        base, number = match.groups()
                        base = series.setdefault(base.casefold(), base)
                        # Keep the printed volume in the title too.
                        roman = "I II III IV V VI VII VIII IX X".split()
                        if number and number.upper() in roman:
                            number = str(roman.index(number.upper()) + 1)
                        prefix = number.zfill(2) + ". " if number else ""
                        return Path("Омнибусы", base), prefix + title
                    return Path("Книги"), title or Path(member.filename).stem
    return Path("Книги"), Path(member.filename).stem


def sources(roots):
    archives, loose = [], []
    for root in roots:
        if not root.is_dir():
            raise ValueError(f"missing directory: {root}")
        for path in root.rglob("*"):
            suffix = path.suffix.lower()
            if suffix not in (".zip", ".fbz", ".fb2") or path.is_symlink() or not path.is_file():
                continue
            if suffix == ".fb2":
                loose.append((path, path.relative_to(root)))
            else:
                archives.append(path)
    return sorted(archives), sorted(loose, key=lambda pair: (not re.match(r"^\d\d[.-]", pair[0].name), pair[0]))


def build(directory, roots):
    archives, loose = sources(roots)
    books, series, used, skipped = {}, {}, set(), []

    def output(sha, source, folder, stem):
        if sha in books:
            books[sha]["sources"].append(source)
            return None
        relative = destination(folder, stem, sha, used)
        books[sha] = {"file": str(relative), "sources": [source], "fb2_sha256": sha}
        target = directory / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        return target

    # Prefer prepackaged books over byte-identical loose copies.
    for path in archives:
        with zipfile.ZipFile(path) as archive:
            members = [m for m in archive.infolist() if m.filename.lower().endswith(".fb2")]
            if not members:
                skipped.append(str(path))
                continue
            for member in members:
                if member.file_size > MAX_FB2:
                    raise ValueError(f"FB2 exceeds reader limit: {path}")
                with archive.open(member) as stream:
                    sha = checksum(stream)
                source = f"{path}!{member.filename}"
                target = output(sha, source, *archive_name(archive, member, series))
                if target is None:
                    continue
                if len(members) == 1 and path.name.lower().endswith((SUFFIX, ".fbz")):
                    shutil.copyfile(path, target)
                    if digest(path) != digest(target):
                        raise ValueError(f"copy mismatch: {path}")
                    books[sha]["copied"] = True
                else:
                    with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED) as new:
                        new.writestr(Path(member.filename).name, archive.read(member))
    for path, relative in loose:
        if path.stat().st_size > MAX_FB2:
            raise ValueError(f"FB2 exceeds reader limit: {path}")
        target = output(digest(path), str(path), *loose_name(relative))
        if target:
            with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED) as new:
                new.write(path, path.name)
    if not books:
        raise ValueError("no FB2 books found")
    return {"books": list(books.values()), "archives_without_fb2": skipped}


def verify(directory, report, folioink):
    by_path = {b["file"]: b for b in report["books"]}
    if {str(p.relative_to(directory)) for p in directory.rglob("*") if p.is_file()} != set(by_path):
        raise ValueError("collection does not match the report")
    for relative, item in by_path.items():
        path = directory / relative
        with zipfile.ZipFile(path) as archive:
            member, = [m for m in archive.infolist() if m.filename.lower().endswith(".fb2")]
            # Read through EOF, checking the ZIP CRC and exact original FB2 bytes.
            with archive.open(member) as stream:
                if checksum(stream) != item["fb2_sha256"]:
                    raise ValueError(f"FB2 checksum mismatch: {path}")
        sha = digest(path)
        if sha != item.setdefault("zip_sha256", sha):
            raise ValueError(f"archive checksum mismatch: {path}")
    result = subprocess.run([folioink, "library", directory], capture_output=True, check=True)
    if result.stderr:
        raise ValueError(result.stderr.decode())
    scanned = json.loads(result.stdout)
    if len(scanned) != len(by_path):
        raise ValueError(f"reader found only {len(scanned)} of {len(by_path)} books")
    for entry in scanned:
        item = by_path[str(Path(entry["path"]).relative_to(directory.resolve()))]
        meta = entry["metadata"]
        item.update(title=meta["title"], series=meta.get("tags", {}).get("series", []))
    print(f"{len(scanned)} books verified, {sum(len(x['sources']) - 1 for x in by_path.values())} duplicates, "
          f"{sum(x.get('copied', False) for x in by_path.values())} archives copied unchanged")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("roots", type=Path, nargs="*", default=[Path.home() / name for name in ("Documents", "Downloads")])
    cli.add_argument("--output", type=Path, default=Path("output/fb2-collection"))
    cli.add_argument("--folioink", type=Path, default=Path("target/release/folioink"))
    cli.add_argument("--verify", action="store_true")
    args = cli.parse_args()
    destination = args.output
    report_path = destination.with_name(destination.name + ".json")
    if args.verify:
        report = json.loads(report_path.read_text(encoding="utf-8"))
        verify(destination, report, args.folioink)
    else:
        if destination.exists() or report_path.exists():
            cli.error("output already exists, use --verify or specify a new --output")
        destination.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
            folder = Path(temp) / "books"
            report = build(folder, args.roots)
            verify(folder, report, args.folioink)
            folder.rename(destination)
    report_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

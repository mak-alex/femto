"""Offline importer integration tests with synthetic books and a temporary shelf."""
import base64
import io
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile

try:
    from PIL import Image
except ImportError:
    Image = None

IMPORTER = Path(__file__).resolve().parents[3] / "scripts/x4-import"
FB2 = """<?xml version="1.0" encoding="UTF-8"?>
<FictionBook xmlns="urn:fb2" xmlns:l="http://www.w3.org/1999/xlink">
 <description><title-info><author><first-name>Мира</first-name>
 <last-name>Лес</last-name></author><book-title>Тамшы</book-title>
 <coverpage><image l:href="#lake"/></coverpage></title-info></description>
 <body><section><p>Көл <strong>жылы</strong>.</p><p>Қыс &amp; күз</p></section></body>
 <body name="notes"><p>Note omitted</p></body><binary id="lake">{image}</binary>
</FictionBook>"""
CONTAINER = b'<container xmlns="urn:epub"><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>'
OPF = b"""<package xmlns="urn:epub" xmlns:dc="urn:dc">
<metadata><dc:creator>Lo</dc:creator><dc:title>Sky</dc:title></metadata>
<manifest>
 <item id="a" href="one.xhtml" media-type="application/xhtml+xml"/>
 <item id="b" href="chapter%202.xhtml" media-type="application/xhtml+xml"/>
 <item id="c" href="art.png" properties="cover-image" media-type="image/png"/>
</manifest><spine><itemref idref="b"/><itemref idref="a"/></spine>
</package>"""


def archive(path, entries):
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as book:
        for name, data in entries.items():
            book.writestr(name, data)


def epub(path, opf=OPF, image=b"", **extra):
    archive(path, {
        "META-INF/container.xml": CONTAINER, "OPS/book.opf": opf,
        "OPS/one.xhtml": b"<html><body><p>Last.</p></body></html>",
        "OPS/chapter 2.xhtml": b'<!DOCTYPE html><html xmlns="urn:html"><head><title>Ignore</title></head>'
                               b'<body><p>Fi<em>rs</em>t.</p><script>ignore()</script>'
                               b'<p hidden="">secret</p></body></html>',
        "OPS/art.png": image, **extra,
    })


class Importer(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.card = self.root / "card"
        self.card.mkdir()
        self.books = self.card / "folioink/books"

    def run_import(self, *files, status=0, pillow=False):
        # -S also exercises the text-only workflow without optional dependencies.
        command = [sys.executable] + ([] if pillow else ["-S"])
        result = subprocess.run(command + [IMPORTER, "--card", self.card, *files],
                                capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, status, result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        return result.stderr

    def test_batch_epub_spine_fb2_zip_and_txt(self):
        src = self.root / "s.epub"
        epub(src)
        other = self.root / "snow.FB2.ZIP"
        archive(other, {"a/b.fb2": FB2.format(image="")})
        txt = self.root / "Sun - Lake.txt"
        txt.write_bytes(b"\xef\xbb\xbfHello\r\nworld")
        before = [p.read_bytes() for p in [src, other, txt]]
        self.run_import(src, other, txt)
        self.assertEqual([p.read_bytes() for p in [src, other, txt]], before)
        self.assertEqual((self.books / "Lo — Sky.txt").read_bytes(), b"First.\n\nLast.\n")
        self.assertEqual((self.books / "Мира Лес — Тамшы.txt").read_text(), "Көл жылы.\n\nҚыс & күз\n")
        self.assertEqual((self.books / "Sun — Lake.txt").read_bytes(), b"Hello\nworld\n")

    def test_old_encoding_and_long_name(self):
        src = self.root / "a.fb2"
        src.write_bytes(FB2.format(image="").replace("UTF-8", "windows-1251")
                        .replace("Тамшы", "../" + "Зима" * 50)
                        .replace("Көл", "Вода")
                        .replace("Қыс &amp; күз", "Утро").encode("cp1251"))
        txt = self.root / "June.txt"
        txt.write_bytes("Лето".encode("cp1251"))
        self.run_import("--txt-encoding", "cp1251", src, txt)
        self.assertEqual((self.books / "June.txt").read_text(), "Лето\n")
        file, = self.books.glob("Мира*.txt")
        self.assertLessEqual(len(file.name.encode()), 96)
        self.assertTrue(file.name.startswith("Мира Лес — Зима"))
        self.assertIn("Утро", file.read_text())

    def test_omnibus_crosses_old_xml_and_text_limits(self):
        src = self.root / "Omnibus.fb2.zip"
        # Split the first UTF-8 character across the 64 KiB input boundary.
        # Stored entries avoid an artificially high ratio on repetitive text.
        opening = b"<FictionBook><body><p>"
        paragraph = ("Глава " * 1024).strip().encode()
        with zipfile.ZipFile(src, "w") as book, book.open("book.fb2", "w") as out:
            out.write(opening.ljust(65535, b" "))
            out.write("Қа<em>ла</em> &amp; дала</p>".encode())
            for _ in range(1600):
                out.write(b"<p>" + paragraph + b"</p>")
            out.write(b"</body><body><p>Omit notes</p></body></FictionBook>")
        self.run_import(src)
        result = self.books / "Omnibus.txt"
        self.assertGreater(result.stat().st_size, 16 * 1024 * 1024)
        with result.open("rb") as stream:
            self.assertEqual(stream.readline(), "Қала & дала\n".encode())
            for _ in range(1600):
                self.assertEqual(stream.readline(), b"\n")
                self.assertEqual(stream.readline(), paragraph + b"\n")
            self.assertEqual(stream.read(), b"")

    @unittest.skipUnless(Image, "Pillow optional")
    def test_pbm_geometry_and_polarity(self):
        image = Image.new("RGB", (128, 192), "white")
        image.paste("black", (0, 0, 64, 192))
        stream = io.BytesIO()
        image.save(stream, "PNG")
        png = stream.getvalue()
        src = self.root / "a.epub"
        epub(src, image=png)
        other = self.root / "b.fb2"
        other.write_text(FB2.format(image=base64.b64encode(png).decode()))
        self.run_import(src, other, pillow=True)
        for name in ("Lo — Sky.pbm", "Мира Лес — Тамшы.pbm"):
            bits = (self.books / name).read_bytes()
            self.assertEqual(bits[:9], b"P4\n64 96\n")
            self.assertEqual(len(bits), 777)
            self.assertEqual(bits[9], 255)
            self.assertEqual(bits[16], 0)

    def test_no_pillow_and_no_overwrite(self):
        src = self.root / "sky.epub"
        epub(src, image=b"placeholder")
        self.assertIn("Pillow unavailable", self.run_import(src))
        protected = self.books / "Lo — Sky.txt"
        protected.write_bytes(b"existing")
        self.run_import(src, protected, status=1)
        self.assertEqual(protected.read_bytes(), b"existing")
        self.assertEqual(list(self.books.iterdir()), [protected])

    def test_refuse_ambiguous_or_unsafe_archives(self):
        files = []
        for key in ("../out", "/absolute", "x\\escape", "name:other"):
            src = self.root / f"unsafe{len(files)}.epub"
            epub(src, **{key: b"x"})
            files.append(src)
        for href in (b"%2e%2e/out", b"https://example.invalid/"):
            src = self.root / f"unsafe{len(files)}.epub"
            epub(src, opf=OPF.replace(b"one.xhtml", href))
            files.append(src)
        link = zipfile.ZipInfo("symlink")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        for entries in ({"1.fb2": FB2, "2.fb2": FB2}, {"1.fb2": FB2, link: "target"},
                        {"1.fb2": FB2, "extra": b"Z" * 100_000}):
            src = self.root / f"unsafe{len(files)}.fb2.zip"
            archive(src, entries)
            files.append(src)
        errors = self.run_import(*files, status=1)
        self.assertEqual(len(errors.splitlines()), len(files))
        self.assertIn("expansion", errors)
        self.assertIn("unsafe archive path", errors)
        self.assertFalse(list(self.books.iterdir()))
        self.assertFalse((self.root / "out").exists())

    def test_no_xml_entity_or_deep_tree(self):
        src = self.root / "bad.fb2"
        src.write_text('<!DOCTYPE FictionBook [<!ENTITY value SYSTEM "file:///forbidden">]>'
                       '<FictionBook><body>&value;</body></FictionBook>')
        deep = self.root / "deep.fb2"
        deep.write_text("<FictionBook><body>" + "<p>" * 65 + "x" + "</p>" * 65 + "</body></FictionBook>")
        errors = self.run_import(src, deep, status=1)
        self.assertIn("DTD", errors)
        self.assertIn("structure too large", errors)
        self.assertFalse(list(self.books.iterdir()))

    def test_bad_input_does_not_block_later_books(self):
        damaged = self.root / "damaged.epub"
        damaged.write_bytes(b"not a zip")
        large = self.root / "oversize.txt"
        with large.open("wb") as output:
            output.truncate(32 * 1024 * 1024 + 1)
        safe = self.root / "readable.fb2"
        safe.write_text(FB2.format(image="!invalid-base64!"))
        errors = self.run_import(damaged, large, safe, status=1)
        self.assertIn("ZIP directory", errors)
        self.assertIn("exceeds 32 MiB", errors)
        self.assertEqual([p.name for p in self.books.iterdir()], ["Мира Лес — Тамшы.txt"])

    def test_preexisting_directory_symlink_is_rejected(self):
        src = self.root / "x.txt"
        src.write_text("A page")
        (self.card / "folioink").symlink_to(self.root, target_is_directory=True)
        self.run_import(src, status=1)
        self.assertFalse((self.root / "books").exists())

    def test_skip_conflicting_sidecar_and_full_shelf(self):
        self.books.mkdir(parents=True)
        src = self.root / "x.txt"
        src.write_text("New")
        cover = self.books / "X.PBM"
        cover.write_bytes(b"existing cover")
        self.assertIn("already in use", self.run_import(src, status=1))
        self.assertEqual(cover.read_bytes(), b"existing cover")
        for number in range(64):
            (self.books / f"{number}.fb2").touch()
        other = self.root / "n.txt"
        other.write_text("New")
        self.assertIn("shelf full", self.run_import(other, status=1))
        self.assertFalse((self.books / other.name).exists())


if __name__ == "__main__":
    unittest.main()

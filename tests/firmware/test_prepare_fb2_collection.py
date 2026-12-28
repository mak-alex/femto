"""Prepare a local collection without accessing the device or user data."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("prepare", ROOT / "scripts/prepare-fb2-collection.py")
prepare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prepare)


class PrepareTests(unittest.TestCase):
    def test_zip_preferred_but_equal_titles_do_not_collapse_distinct_books(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "result"
            source = Path(tmp) / "source"
            source.mkdir()
            book = "<FictionBook><book-title>Мир: Омнибус. Том II</book-title></FictionBook>".encode()
            archive = source / "raw.FB2.ZIP"
            with zipfile.ZipFile(archive, "w") as out:
                out.writestr("book.fb2", book)
            with zipfile.ZipFile(source / "other.zip", "w") as out:
                out.writestr("readme.txt", "test")
            (source / "first.fb2").write_bytes(book)
            (source / "second.fb2").write_bytes(book + b"\n")
            report = prepare.build(target, [source])
            self.assertEqual(len(report["archives_without_fb2"]), 1)
            first, second = report["books"]
            self.assertEqual(len(first["sources"]), 2)
            self.assertEqual(first["file"], "Омнибусы/Мир/02. Мир - Омнибус. Том II.fb2.zip")
            self.assertEqual((target / first["file"]).read_bytes(), archive.read_bytes())
            with zipfile.ZipFile(target / second["file"]) as out:
                self.assertEqual(out.read("second.fb2"), book + b"\n")

    def test_fat_collision_and_utf8_budget_keep_number_and_year(self):
        used = set()
        stem = "01.05.Имя Фамилия-" + "Длинное название" * 20 + "-1991"
        first = prepare.destination(Path("Папка"), stem, "a" * 64, used)
        second = prepare.destination(Path("папка"), stem.lower(), "b" * 64, used)
        self.assertNotEqual(str(first).casefold(), str(second).casefold())
        for path in (first, second):
            self.assertLessEqual(len(str(path).encode()), prepare.MAX_PATH)
            self.assertTrue(path.name.startswith("01.05."))
            self.assertIn("-1991", path.name)


if __name__ == "__main__":
    unittest.main()

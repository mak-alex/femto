"""Run with python3 -B -m unittest discover -s tools/world-builder."""
import io
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from server import Workbench, archive, compile_engine, imported, reader_language, sample


class AuthoringTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Workbench(compile_engine(), sample())

    @classmethod
    def tearDownClass(cls):
        cls.work.close()

    def test_untouched_fields_and_images_roundtrip(self):
        book = dict(self.work.initial["book"], extra={"черновик": [1, True, None]})
        payload = dict(self.work.initial, book=book)
        self.assertEqual(imported(archive(payload)), payload)
        with self.assertRaises(ValueError):
            imported(b'{"format":3,"format":2}')

    def test_archive_never_accepts_paths_as_picture_ids(self):
        raw = io.BytesIO()
        with zipfile.ZipFile(raw, "w") as z:
            z.writestr("world.json", json.dumps(self.work.initial["book"]))
            z.writestr("art/../bad.pbm", b"x")
        with self.assertRaises(ValueError):
            imported(raw.getvalue())

    def test_session_isolated_from_export_and_new_game(self):
        payload = json.dumps(dict(self.work.initial, seed=42, role=0)).encode()

        def resume(key):
            return self.work.handle("step", json.dumps(dict(key=key, input=dict(op="resume"))).encode())

        initial = self.work.handle("start", payload)
        self.assertTrue(initial["game"]["choices"])
        self.assertEqual(self.work.handle("pack", payload)[:5], b"FQST\x03")
        self.assertEqual(resume(initial["key"]), initial["game"])
        self.work.handle("start", payload)
        with self.assertRaises(ValueError):
            resume(initial["key"])

    def test_external_input_cannot_invoke_a_command(self):
        with self.assertRaises(ValueError):
            self.work.handle("other", b"{}")
        with self.assertRaises(ValueError):
            self.work.handle("check", b'{"walks":20000}')

    def test_reader_language_is_a_live_read_only_preference(self):
        with tempfile.TemporaryDirectory() as folder:
            profiles = [Path(folder) / str(i) for i in range(3)]
            work = Workbench(None, {}, profiles)
            self.assertEqual(reader_language(profiles), "ru")
            profiles[0].write_text("{")
            profiles[1].write_text('{"ui_language":"de"}')
            profiles[2].write_text('{"ui_language":"en","books":{"private":{}}}')
            self.assertEqual(work.handle("language", b""), {"language": "en"})
            profiles[0].write_text('{"ui_language":"ru"}')
            self.assertEqual(work.handle("language", b""), {"language": "ru"})
            self.assertEqual(reader_language([profiles[2]]), "en")
            profiles[0].write_text('{"ui_language":"kk"}')
            self.assertEqual(work.handle("language", b""), {"language": "kk"})
            self.assertIn("private", profiles[2].read_text())

    def test_edited_translation_applies_to_trial_and_resume_only(self):
        project = imported(archive(self.work.initial))
        book = project["book"]
        room = next(r for r in book["world"]["rooms"] if r["id"] == book["start"])
        room["title"] = "Перед грозой"
        book["translations"]["en"][room["title"]] = "Before the Storm"
        self.assertEqual(imported(archive(project)), project)
        book["translations"]["kk"][room["title"]] = "Дауыл алдында"
        for language, expected in [("kk","Дауыл алдында"),("en", "Before the Storm"), ("ru", "Перед грозой")]:
            payload = json.dumps(dict(project, language=language, seed=42, role=0)).encode()
            initial = self.work.handle("start", payload)
            self.assertEqual(initial["game"]["room"], expected)
            resume = json.dumps({"key": initial["key"], "input": {"op": "resume"}}).encode()
            self.assertEqual(self.work.handle("step", resume)["room"], expected)
        with self.assertRaises(ValueError):
            self.work.handle("start", b'{"language":"invalid"}')

    def test_review_notes_stay_in_source_and_never_change_the_game(self):
        project = imported(archive(self.work.initial))
        def build():
            return self.work.handle("pack", json.dumps(dict(project, seed=42)).encode())
        expected = build()
        book = project["book"]
        key = next(iter(book["translations"]["en"]))
        book["translation_review"] = {key: "Старое название"}
        self.assertEqual(imported(archive(project)), project)
        self.assertEqual(build(), expected)
        book["translations"]["kk"]["Кілт"] = "Тексеру"
        book["translation_review"] = {"kk": {"Кілт": "Бұрын"}, "en": {key: "Old"}}
        expected = build()
        book["translation_review"] = {"Кілт":"Бұрын"}
        self.assertEqual(build(), expected)
        for invalid in [None, [], {"en":{"Кілт":"Бұрын"}}, {"kk":{"Кілт":"Кілт"}}, {key: key}, {"absent_key": "Old"}, {key: 5}, {key: "x"*1025}]:
            book["translation_review"] = invalid
            with self.assertRaises(ValueError):
                build()


if __name__ == "__main__":
    unittest.main()

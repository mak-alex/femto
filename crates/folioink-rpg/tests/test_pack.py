"""Run with python3 -m unittest discover -s crates/folioink-rpg/tests."""
import copy
import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import pack

SHORT = ROOT / "examples" / "viy" / "Вий.json"
WORLD = ROOT / "examples" / "viy-mud" / "Вий — Три ночи.json"


class PackTests(unittest.TestCase):
    def test_reproduce_both_packages(self):
        for source in (SHORT, WORLD):
            with self.subTest(source=source):
                fixture = ROOT / "tests" / "fixtures" / source.with_suffix(".fquest").name
                self.assertEqual(fixture.read_bytes(), pack.pack(source))

    def test_invalid_world(self):
        campaign = json.loads(WORLD.read_text(encoding="utf-8"))
        world = campaign.pop("world")
        for key, field, value in (
            ("rooms", "variants", [{"text": "Светло.", "requires": ["undefined"]}]),
            ("rooms", "variants", [{"text": "Темно.", "night": 1}]),
            ("rooms", "exits", ["missing"]),
            ("rooms", "actions", [{"id": "oops", "label": "Пуск", "success": {"text": "Да.", "ending": "missing"}}]),
            ("npcs", "route", []),
            ("enemies", "speed", 10),
            ("items", "heal", 100),
        ):
            with self.subTest(section=key, field=field, value=value):
                bad = copy.deepcopy(world)
                bad[key][0][field] = value
                with self.assertRaises(ValueError):
                    pack.validate_world(campaign, bad)
        for key, field in (("npcs", "route"), ("enemies", "attack"), ("items", "price")):
            with self.subTest(missing=field):
                bad = copy.deepcopy(world)
                del bad[key][0][field]
                with self.assertRaises(ValueError):
                    pack.validate_world(campaign, bad)


if __name__ == "__main__":
    unittest.main()

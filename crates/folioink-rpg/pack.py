"""Pack an FQST adventure (v1 scenes, v2 world or v3 indexed campaign) and art/*.pbm (P4, 432x164).
Example: python3 pack.py examples/viy/Вий.json /path/to/folioink/games/Вий.fquest
"""
import argparse
import json
import re
from pathlib import Path
from struct import Struct
from zlib import crc32

ROOT = Path(__file__).resolve().parent
HEADER = Struct("<4sHHIIII")
ENTRY = Struct("<B3x32sIII")


def require(ok, what):
    if not ok:
        raise ValueError(f"Invalid {what}")


def identifier(name):
    require(isinstance(name, str) and re.fullmatch("[a-z0-9_-]{1,32}", name), f"ID {name!r}")
    return name


def compact(obj, limit):
    raw = json.dumps(obj, ensure_ascii=False, separators=(",", ":"), allow_nan=False).encode()
    require(len(raw) <= limit, f"record size for {obj.get('id', 'world')} ({len(raw)} > {limit})")
    return raw


def bitmap(folder, name):
    path = folder / "art" / (identifier(name) + ".pbm")
    raw = path.read_bytes()
    # PBM stores black as 1, most significant bit first, 54 bytes per row.
    header = re.match(rb"P4\s+432\s+164(?:\r\n|\s)", raw)
    require(header and len(raw) == header.end() + 54 * 164, path)
    return raw[header.end():]


def lines(obj, **limits):
    for key, n in limits.items():
        s = obj[key]
        require(isinstance(s, str) and s.strip() and len(s) <= n and
                all(ord(c) >= 32 and not 127 <= ord(c) < 160 for c in s), f"{key} (max {n}): {s!r}")


def integer(n, low, high):
    return type(n) is int and low <= n <= high


def unique_fields(pairs):
    # A duplicated choice key can silently discard its cost, gate or outcome.
    obj = {}
    for key, value in pairs:
        require(key not in obj, f"duplicate JSON key {key!r}")
        obj[key] = value
    return obj


def validate_metadata(book):
    require(integer(book["format"], 1, 3) and integer(book["revision"], 1, 0xffffffff), "version")
    identifier(book["id"])
    lines(book, title=25, author=30, blurb=92, name=15)
    require(isinstance(book["skills"], list) and len(book["skills"]) == 3, "skills")
    for skill in book["skills"]:
        lines({"skill": skill}, skill=12)
    roles, items = book["roles"], book["items"]
    require(1 <= len(roles) <= 3 and len({identifier(r["id"]) for r in roles}) == len(roles), "roles")
    for r in roles:
        identifier(r["icon"])
        lines(r, label=20, hint=32, story=125)
        require(integer(r["hp"], 1, 99) and integer(r["gold"], 0, 99) and len(r["values"]) == 3
                and all(integer(v, 0, 6) for v in r["values"]), r["id"])
    require(len(items) <= 3, "item count")
    for name, item in items.items():
        lines(item, label=10)
        require(identifier(name) not in ("hp", "gold") and integer(item["count"], 0, 99), name)


def validate(book, scenes):
    items = book["items"]
    ids = {identifier(s["id"]) for s in scenes}
    require(len(ids) == len(scenes) and book["start"] in ids, "scene IDs")
    for scene in scenes:
        key = scene["id"]
        lines(scene, title=25, phase=14, text=125)
        choices = scene.get("choices", [])
        if scene.get("ending") is True:
            require(not choices and key != book["start"], key)
            continue
        require(1 <= len(choices) <= 4 and any(not c.get("need") and not c.get("cost")
                                               for c in choices), key)
        for c in choices:
            lines(c, label=27)
            identifier(c["icon"])
            require(c["to"] in ids, key)
            if "hint" in c:
                lines(c, hint=32)
            if any(k in c for k in ("skill", "dc", "fail", "success", "failure")):
                require(integer(c["skill"], 0, 2) and integer(c["dc"], 2, 18) and c["fail"] in ids, key)
                lines(c, success=125, failure=125)
            for group in ("cost", "need", "gain"):
                for name, n in c.get(group, {}).items():
                    require((name in items or name in ("hp", "gold")) and integer(n, 1, 99), key)


def validate_world(book, world):
    def fields(row, required, optional=""):
        expected = set(required.split())
        missing = expected - row.keys()
        extra = row.keys() - expected - set(optional.split())
        require(not missing and not extra, f"{row.get('id', 'entry')}: missing {missing}, unknown {extra}")
        for key in ("shuffle", "aggressive", "vigil", "night", "rest"):
            if key in row:
                require(isinstance(row[key], bool), key)
        for key in ("requires", "unless", "flags", "actions", "route", "exits"):
            if key in row:
                require(isinstance(row[key], list), key)

    paged = book["format"] == 3
    require(not book["items"], "items belong in world")
    fields(world, "rooms endings death timeout limit", "items npcs enemies quests events gear" + (" living tactics" if paged else ""))
    keys = {"rooms": 32, "items": 24, "npcs": 16, "enemies": 16, "quests": 16, "endings": 16}
    if paged:
        keys = {"rooms": 2048, "items": 2048, "npcs": 512, "enemies": 512, "quests": 1024, "endings": 256}
    clock_limit = 10000 if paged else 1000
    ids = {}
    for key, limit in keys.items():
        entries = world.get(key, [])
        ids[key] = {identifier(row["id"]) for row in entries}
        require(isinstance(entries, list) and len(ids[key]) == len(entries) <= limit, key)
    rooms, endings = ids["rooms"], ids["endings"]
    roles = {r["id"] for r in book["roles"]}
    require(book["start"] in rooms and {world["death"], world["timeout"]} <= endings, "entry points")
    require(integer(world["limit"], 1, clock_limit), "threat limit")
    require(not ids["items"] & {"hp", "gold"}, "reserved item name")
    require(not rooms & endings, "room/ending ID collision")

    def bounds(row, **limits):
        for name, (low, high) in limits.items():
            if name in row:
                require(integer(row[name], low, high), f"{row.get('id', '')}.{name}")

    def inventory(items, money=False):
        for name, n in items.items():
            require((name in ids["items"] or money and name == "gold") and integer(n, 1, 99), name)

    used, flags, actions = set(), set(), set()
    for role, stuff in world.get("gear", {}).items():
        require(role in roles, role)
        inventory(stuff)
    for row in world.get("items", []):
        fields(row, "id label text price", "heal weapon armor count")
        lines(row, label=28, text=150)
        bounds(row, price=(0, 999), heal=(1, 99), weapon=(1, 9), armor=(1, 9), count=(0, 99))
        require(len(row.keys() & {"heal", "weapon", "armor"}) <= 1, row["id"])
    for row in world.get("quests", []):
        fields(row, "id title text start done")
        lines(row, title=28, text=150)
        used.update((row["start"], row["done"]))
    for row in world["endings"]:
        fields(row, "id title text", "art")
        lines(row, title=28, text=150)
    events = world.get("events", [])
    require(isinstance(events, list) and len(events) <= (2048 if paged else 32), "events")
    for row in events:
        fields(row, "at text", "threat flag")
        lines(row, text=150)
        bounds(row, at=(0, clock_limit), threat=(-99, 99))
        if "flag" in row:
            flags.add(identifier(row["flag"]))
    for row in world.get("npcs", []) + world.get("enemies", []):
        lines(row, name=28, text=150)
        bounds(row, period=(1, 48))
        if "route" in row:
            route = row["route"]
            require(isinstance(route, list) and 1 <= len(route) <= 24 and set(route) <= rooms, row["id"])
        inventory(row.get("stock", {}))
        inventory(row.get("loot", {}))
    for row in world.get("npcs", []):
        fields(row, "id name text route", "period shuffle stock actions")
    for row in world.get("enemies", []):
        fields(row, "id name text room hp dc attack speed style",
               "loot gold xp flag route period shuffle aggressive")
        require(row["room"] in rooms and row["style"] in ("guard", "brute", "quick"), row["id"])
        bounds(row, hp=(1, 99), dc=(2, 18), attack=(1, 15), speed=(0, 9), xp=(0, 9), gold=(0, 999))
        if "flag" in row:
            flags.add(identifier(row["flag"]))

    graph = {}
    for row in world["rooms"]:
        fields(row, "id title text exits", "art rest requires locked actions variants")
        lines(row, title=28, text=150)
        exits = set(row["exits"])
        require(exits <= rooms and len(exits) == len(row["exits"]) <= 12, row["id"])
        graph[row["id"]] = exits
        used.update(row.get("requires", []))
        if "locked" in row:
            lines(row, locked=40)
        variants = row.get("variants", [])
        require(isinstance(variants, list) and len(variants) <= 16, f"{row['id']} variants")
        for variant in variants:
            fields(variant, "text", "requires night")
            lines(variant, text=150)
            used.update(variant.get("requires", []))
    reached = {book["start"]}
    queue = [book["start"]]
    while queue:
        for target in graph[queue.pop()] - reached:
            reached.add(target)
            queue.append(target)
    require(rooms == reached, f"unreachable rooms {sorted(rooms - reached)}")

    for row in world["rooms"] + world.get("npcs", []):
        for a in row.get("actions", []):
            fields(a, "id label success",
                   "hint icon need cost requires unless rep role skill dc failure locked from through night vigil")
            key = identifier(a["id"])
            require(key not in actions and len(actions) < (16384 if paged else 128), f"action {key}")
            actions.add(key)
            lines(a, label=28)
            if "hint" in a:
                lines(a, hint=40)
            if "locked" in a:
                lines(a, locked=40)
            if "icon" in a:
                identifier(a["icon"])
            bounds(a, skill=(0, 2), dc=(2, 18), rep=(-99, 99), **{"from": (0, clock_limit), "through": (0, clock_limit)})
            require(a.get("from", 0) <= a.get("through", clock_limit), key)
            require("role" not in a or a["role"] in roles, key)
            require(("skill" in a) == ("dc" in a) == ("failure" in a), key)
            used.update(a.get("requires", []))
            used.update(a.get("unless", []))
            require(not (a.get("vigil") and a.get("night") is False), key)
            inventory(a.get("need", {}), True)
            inventory(a.get("cost", {}), True)
            for effect in [a["success"]] + ([a["failure"]] if "failure" in a else []):
                fields(effect, "text", "flags gain xp rep hp threat ending")
                lines(effect, text=150)
                flags.update(identifier(f) for f in effect.get("flags", []))
                inventory(effect.get("gain", {}), True)
                bounds(effect, xp=(0, 9), rep=(-99, 99), hp=(-99, 99), threat=(-99, 99))
                require("ending" not in effect or effect["ending"] in endings, key)
    for key in ("living", "tactics"):
        if key in world:
            require(isinstance(world[key], dict), key)
            flags.update(output_flags(world[key]))
    require(len(flags) <= (8192 if paged else 128) and used <= flags, f"flags {len(flags)}, undefined {sorted(used - flags)}")


def output_flags(node):
    """Only effects introduce flags. Conditions such as 'requires' cannot."""
    if isinstance(node, list):
        for item in node:
            yield from output_flags(item)
    elif isinstance(node, dict):
        for key, value in node.items():
            if key == "flags":
                require(isinstance(value, list), "flags")
                yield from map(identifier, value)
            else:
                yield from output_flags(value)


def pages(world):
    """Retain map edges, movement and global tables in the world manifest.

    Include page checksums in the manifest so changing even one action also
    changes the package fingerprint used for save files.
    """
    for kind, table in ((4, "rooms"), (5, "npcs")):
        for row in world.get(table, []):
            section = {k: row.pop(k) for k in ("text", "variants", "actions") if k in row}
            data = compact(section, 256 * 1024)
            row["page"] = {
                "crc": crc32(data),
                "actions": [a["id"] for a in section.get("actions", [])],
                "flags": sorted(set(output_flags(section))),
            }
            yield kind, row["id"], data


def dictionary(entries):
    """A small on-card index, followed by source/target pairs in hash order.

    Keep source text to check hash collisions when looking up composed messages
    and to allow a workshop to round-trip the dictionary without the source.
    """
    require(isinstance(entries, dict) and len(entries) <= 16384, "translation count")
    pairs = []
    for key, value in entries.items():
        lines({"source": key, "translation": value}, source=1024, translation=512)
        src = key.encode()
        data = src + b"\0" + value.encode()
        require(len(data) <= 8192, "translation pair")
        pairs.append((crc32(src), data))
    index, body = bytearray(Struct("<I").pack(len(pairs))), bytearray()
    for key, data in sorted(pairs):
        index += Struct("<II").pack(key, 4 + 8 * len(pairs) + len(body))
        body += data
    require(len(index) + len(body) <= 4 * 1024 * 1024, "translation size")
    return index + body


def pack(source):
    book = json.loads(source.read_text(encoding="utf-8-sig"), object_pairs_hook=unique_fields)
    book.setdefault("revision", 1)
    version = book["format"]
    translations = book.pop("translations", {})
    require(isinstance(translations, dict) and len(translations) <= 2 and
            (not translations or version == 3 and set(translations) <= {"en", "ru", "kk"}),
            "translations (v3 supports up to two translations, en, ru or kk)")
    # Editorial notes are saved in the source only. Never include old wording
    # in metadata, story pages, the translation index or the save fingerprint.
    if "translation_review" in book:
        pending = book.pop("translation_review")
        require(version == 3 and translations and isinstance(pending, dict)
                and all(isinstance(words, dict) for words in translations.values()), "translation_review")
        # Older projects store a single flat map. A trilingual project can
        # have a different pending decision for each target language.
        if all(isinstance(notes, dict) for notes in pending.values()):
            require(pending.keys() <= translations.keys(), "translation_review")
            groups = [(translations[language].keys(), notes) for language, notes in pending.items()]
        else:
            known = {key for words in translations.values() for key in words}
            groups = [(known, pending)]
        for keys, notes in groups:
            require(len(notes) <= 16384 and notes.keys() <= keys, "translation_review")
            for key, old in notes.items():
                lines({"previous": old}, previous=1024)
                require(key != old, "unchanged translation_review")
    if "source_language" in book:
        require(book["source_language"] in ("en", "ru", "kk")
                and book["source_language"] not in translations, "source_language")
    validate_metadata(book)
    if version == 1:
        scenes = book.pop("scenes")
        validate(book, scenes)
        records = [(1, s["id"], compact(s, 16384)) for s in scenes]
    else:
        world = book.pop("world")
        validate_world(book, world)
        records = list(pages(world)) if version == 3 else []
        data = compact(world, 4 * 1024 * 1024 if version == 3 else 96 * 1024)
        book["world_crc"] = crc32(data)
        records.append((3, "world", data))
        scenes = world["rooms"] + world["endings"]
    meta = compact(book, 4096)
    images = {book["cover"]} | {s["art"] for s in scenes if "art" in s}
    records.extend((2, k, bitmap(source.parent, k)) for k in sorted(images))
    records.extend((6, lang, dictionary(entries)) for lang, entries in translations.items())
    require(len(records) <= 65536, "record count")
    offset = HEADER.size + len(meta) + ENTRY.size * len(records)
    table, body = bytearray(), bytearray()
    for kind, name, data in sorted(records):
        table += ENTRY.pack(kind, name.encode("ascii"), offset, len(data), crc32(data))
        body += data
        offset += len(data)
    return HEADER.pack(b"FQST", version, version, offset, len(meta), crc32(meta), len(records)) + meta + table + body


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", nargs="?", type=Path, default=ROOT / "examples/viy/Вий.json")
    parser.add_argument("destination", nargs="?", type=Path)
    args = parser.parse_args()
    dest = args.destination or args.source.with_suffix(".fquest")
    if dest.resolve() == args.source.resolve() or dest.suffix.lower() != ".fquest":
        parser.error("Choose a separate .fquest output path")
    try:
        packed = pack(args.source)
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(packed)
    except (OSError, KeyError, TypeError, ValueError, AttributeError) as error:
        parser.error(str(error))
    print(f"{dest} ({len(packed)} bytes)")

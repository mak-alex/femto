"""Loopback-only offline campaign editor. Files supplied over HTTP never
become host paths or shell arguments. Only run the repository's fixed tools.
"""
import argparse
import base64
import io
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import threading
import webbrowser
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RPG = ROOT / "crates/folioink-rpg"
sys.path.insert(0, str(RPG))
import pack

LIMIT = 48 * 1024 * 1024
STATIC = {"": ("index.html", "text/html"), "style.css": ("style.css", "text/css"),
          "app.js": ("app.js", "text/javascript"), "forms.js": ("forms.js", "text/javascript")}


DEFAULT_PROFILES = tuple(ROOT / "output" / name for name in
                         ("viy-v3/reader.json", "simulator.json", "simulator-games.json"))


def reader_language(profiles):
    """Read only the simulator's language. Never expose or edit reading history."""
    for path in profiles:
        try:
            if not path.is_file() or path.is_symlink():
                continue
            with path.open("rb") as stream:
                state = json.loads(stream.read(4 * 1024 * 1024))
            if isinstance(state, dict) and state.get("ui_language") in ("en", "ru", "kk"):
                return state["ui_language"]
        except (OSError, ValueError, RecursionError):
            continue
    return "ru"


def compile_engine():
    result = subprocess.run(["cargo", "+stable", "build", "--offline", "--locked", "-p", "folioink-rpg",
                             "--example", "builder", "--message-format=json-render-diagnostics"],
                            cwd=ROOT, check=True, text=True, stdout=subprocess.PIPE)
    for line in result.stdout.splitlines():
        row = json.loads(line)
        if row.get("target", {}).get("name") == "builder" and row.get("executable"):
            return row["executable"]
    raise RuntimeError("Не найден движок")


def decode(raw):
    return json.loads(raw.decode("utf-8-sig"), object_pairs_hook=pack.unique_fields)


def source(book, assets):
    if not isinstance(book, dict) or book.get("format") != 3 or not isinstance(book.get("world"), dict):
        raise ValueError("Нужен исходник модуля FQST 3")
    art = {}
    for name, raw in assets:
        if len(raw) > 12288 or len(art) > 2048:
            raise ValueError("Неверный размер иллюстрации")
        if name in art:
            raise ValueError("Повторяется иллюстрация " + name)
        art[pack.identifier(name)] = base64.b64encode(raw).decode()
    return {"book": book, "art": art}


def project(path):
    return source(decode(path.read_bytes()), ((f.stem, f.read_bytes()) for f in
                  (path.parent / "art").glob("*.pbm") if f.is_file() and not f.is_symlink()))


def sample():
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "world.json"
        subprocess.run([sys.executable, "-B", RPG / "examples/viy-v3/build.py",
                        path.with_suffix(".fquest"), "--json", path], cwd=ROOT,
                       check=True, stdout=subprocess.DEVNULL)
        return project(path)


def archive(payload):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as z:
        z.writestr("world.json", json.dumps(payload["book"], ensure_ascii=False, indent=2) + "\n")
        for key, data in payload["art"].items():
            z.writestr("art/" + pack.identifier(key) + ".pbm", base64.b64decode(data, validate=True))
    return out.getvalue()


def imported(raw):
    if not raw.startswith(b"PK"):
        return source(decode(raw), [])
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        entries = z.infolist()
        if len(entries) > 2050 or sum(f.file_size for f in entries) > LIMIT:
            raise ValueError("Слишком большой проект")
        # Never extract archives. Only read the recognised source and P4 bitmaps.
        return source(decode(z.read("world.json")), (
            (f.filename[4:-4], z.read(f)) for f in entries
            if f.filename.startswith("art/") and f.filename.endswith(".pbm")))


class Session:
    def __init__(self, engine):
        self.folder = tempfile.TemporaryDirectory()
        self.key = secrets.token_urlsafe(16)
        self.engine = engine
        self.process = None

    def start(self, payload):
        root = Path(self.folder.name)
        (root / "art").mkdir()
        for key, data in payload["art"].items():
            name = pack.identifier(key)
            if len(data) > 16384:
                raise ValueError("Файл PBM слишком большой")
            (root / "art" / (name + ".pbm")).write_bytes(base64.b64decode(data, validate=True))
        path = root / "world.json"
        book = payload["book"]
        if book["format"] != 3:
            raise ValueError("Нужен формат 3")
        path.write_text(json.dumps(book, ensure_ascii=False), encoding="utf-8")
        packed = pack.pack(path)
        (root / "games").mkdir()
        (root / "games/main.fquest").write_bytes(packed)
        self.process = subprocess.Popen([self.engine, root], cwd=ROOT, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, text=True, encoding="utf-8")
        return packed

    def send(self, message):
        line = json.dumps(message, separators=(",", ":"))
        if len(line) > 4096:
            raise ValueError("Слишком длинная команда")
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()
        result = json.loads(self.process.stdout.readline())
        if "error" in result:
            raise ValueError(result["error"])
        return result

    def close(self):
        if self.process:
            self.process.stdin.close()
            try:
                self.process.wait(timeout=1)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
            self.process.stdout.close()
        self.folder.cleanup()


class Workbench:
    def __init__(self, engine, initial, profiles=DEFAULT_PROFILES):
        self.initial = initial
        self.profiles = profiles
        self.engine = engine
        self.session = None
        self.lock = threading.Lock()

    def close(self):
        if self.session:
            self.session.close()
            self.session = None

    def handle(self, action, raw):
        if action == "language":
            return {"language": reader_language(self.profiles)}
        if action == "open":
            return imported(raw)
        if action == "initial":
            return self.initial
        if action == "sample":
            return sample()
        payload = decode(raw)
        if action == "save":
            return archive(payload)
        if action == "step":
            if self.session is None or payload["key"] != self.session.key:
                raise ValueError("Сеанс закончился. Откройте новую партию.")
            return self.session.send(payload["input"])
        if action not in {"check", "pack", "start"}:
            raise ValueError("Неизвестная операция")
        walks = payload.get("walks", 0) if action == "check" else 0
        if walks not in (0, 100, 1000):
            raise ValueError("Выберите 100 или 1000 партий")
        language = payload.get("language", "ru")
        if language not in ("en", "ru", "kk"):
            raise ValueError("Language must be en, ru or kk")
        trial = Session(self.engine)
        try:
            packed = trial.start(payload)
            audit = trial.send({"op": "check", "seed": payload["seed"], "walks": walks,
                                "language": language})
            if action == "pack":
                return packed
            if action == "start":
                screen = trial.send({"op": "start", "role": payload["role"], "seed": payload["seed"],
                                     "language": language})
                self.close()
                self.session = trial
                return {"key": trial.key, "game": screen}
            return dict(audit, size=len(packed))
        finally:
            if trial is not self.session:
                trial.close()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def allowed(self):
        return self.headers.get("Host") == self.server.host and self.path.startswith(self.server.token)

    def respond(self, data, mime="application/json", code=200):
        if not isinstance(data, bytes):
            data = json.dumps(data, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy",
                         "default-src 'self'; img-src 'self' data:; object-src 'none'; "
                         "frame-ancestors 'none'; base-uri 'none'; form-action 'none'")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        key = self.path[len(self.server.token):]
        if not self.allowed() or key not in STATIC:
            return self.send_error(404)
        name, mime = STATIC[key]
        self.respond((HERE / name).read_bytes(), mime + ";charset=utf-8")

    def do_POST(self):
        if not self.allowed() or self.headers.get("Origin") != "http://" + self.server.host:
            return self.send_error(403)
        try:
            n = int(self.headers["Content-Length"])
            if not 0 <= n <= LIMIT:
                raise ValueError("Размер проекта превышает 48 МиБ")
            raw = self.rfile.read(n)
            key = self.path[len(self.server.token):]
            work = self.server.work
            with work.lock:
                result = work.handle(key, raw)
        except (OSError, KeyError, ValueError, TypeError, AttributeError, IndexError, OverflowError,
                RecursionError, zipfile.BadZipFile, RuntimeError, subprocess.SubprocessError) as exc:
            self.respond({"error": str(exc)[:450]}, code=400)
            return
        self.respond(result, "application/octet-stream" if isinstance(result, bytes) else "application/json")


def main():
    parser = argparse.ArgumentParser(description="Редактор приключений FolioInk")
    parser.add_argument("source", type=Path, nargs="?", help="Исходник JSON с соседней папкой art")
    parser.add_argument("--no-open", action="store_true", help="Только вывести адрес")
    parser.add_argument("--state", type=Path, help="Профиль симулятора для языка интерфейса")
    args = parser.parse_args()
    engine = compile_engine()
    workshop = Workbench(engine, project(args.source) if args.source else sample(),
                         (args.state,) if args.state else DEFAULT_PROFILES)
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.work = workshop
        server.host = f"127.0.0.1:{server.server_port}"
        server.token = "/" + secrets.token_urlsafe(24) + "/"
        url = "http://" + server.host + server.token
        print(url, flush=True)
        if not args.no_open:
            webbrowser.open(url)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            workshop.close()


if __name__ == "__main__":
    main()

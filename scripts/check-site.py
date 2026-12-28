"""Check the rendered GitHub Pages artifact offline at its deployed subpath."""

import base64
import hashlib
import json
import re
import struct
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parents[1] / "_site"
SITE = "https://mak-alex.github.io/folioink/"
FOLIOWAKE = "https://mak-alex.github.io/foliowake/"
REPOSITORY = "https://github.com/mak-alex/folioink/blob/main/"
SETUP_RELEASE = "https://github.com/mak-alex/folioink/releases/tag/v0.3.0"
LOCALES = {"en": "", "ru": "ru/", "kk": "kk/"}
SCREENS = ("home", "library", "viy", "translations")
IMAGES = {name: (480, 800) for name in (*SCREENS, "foliowake", "footnote", "x4", "x4-sleep")}
IMAGES.update(workshop=(1440, 920), social=(1200, 630))


def require(condition, message):
    if not condition:
        raise SystemExit(message)


class Page(HTMLParser):
    def __init__(self, locale, directory, installer=False):
        super().__init__()
        self.url = SITE + directory
        self.ids = set()
        self.links = set()
        self.current_link = None
        self.setup_links = []
        self.resources = set()
        self.screens = []
        self.alternates = {}
        self.targets = None
        self.canonical = self.language = self.image = self.twitter = None
        html = (ROOT / directory / "index.html").read_text(encoding="utf-8")
        self.feed(html)
        self.close()
        require(self.setup_links == [SETUP_RELEASE], f"{self.url} expected one folioink-setup.bin link to v0.3.0")
        require(self.language == locale, f"{self.url} has the wrong html language")
        require(self.canonical == self.url, f"{self.url} has a broken canonical URL")
        suffix = "install/" if installer else ""
        for code, path in LOCALES.items():
            require(self.alternates.get(code) == SITE + path + suffix, f"{self.url} missing alternate {code}")
        x4 = json.loads((ROOT / "install/pin-x4.json").read_text(encoding="utf-8"))
        tag = x4["release_tag"]
        require("https://github.com/mak-alex/folioink/releases/tag/" + tag in self.links,
                f"{self.url} missing X4 release link")
        require("Preview " + tag.split("-")[-1] in html, f"{self.url} missing X4 preview version")
        if installer:
            require({"usb-go", "usb-save", "usb-saved", "usb-consent", "usb-cancel", "usb-status",
                     "usb-error", "usb-progress", "usb-messages", "usb-x4-help", "usb-picco-help"} <= self.ids,
                    f"{self.url} missing a USB control")
            picco = json.loads((ROOT / "install/pin.json").read_text(encoding="utf-8"))
            for model, pin in (("x4", x4), ("picco", picco)):
                require(self.targets and self.targets.get(model) == {
                    key: pin[key] for key in ("version", "sha256", "chip", "release_tag") if key in pin
                }, f"{self.url} stale {model} target")
            files = ["assets/styles.css", "assets/install.css", "install/ui.mjs"]
            names = ("home", "x4", "social")
        else:
            require(self.url + "install/" in self.links, f"{self.url} missing localized installer link")
            require(self.url + "install/#x4" in self.links, f"{self.url} missing localized X4 installer link")
            require(tuple(self.screens) == SCREENS, f"{self.url} unexpected Picco screens: {self.screens}")
            require("foliowake" in self.ids, f"{self.url} missing anchor for links from FolioWake")
            require(FOLIOWAKE + directory + "#picco" in self.links, f"{self.url} missing link to FolioWake")
            files = ["assets/styles.css", "assets/interactions.js"]
            names = IMAGES
        for name in files:
            revision = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()[:12]
            require(f"{SITE}{name}?v={revision}" in self.resources, f"{self.url} stale {name} URL")
        images = {f"{SITE}assets/{locale}/{name}.png": IMAGES.get(name, (480, 800)) for name in names}
        require(self.image == self.twitter == f"{SITE}assets/{locale}/social.png",
                f"{self.url} missing localized social preview")
        self.resources.add(self.image)
        png = {url for url in self.resources | self.links if urlsplit(url).path.endswith(".png")}
        require(png == images.keys(), f"{self.url} missing or unexpected image: {png ^ images.keys()}")
        for url, size in images.items():
            path = check_resource(url)
            with path.open("rb") as file:
                header = file.read(24)
            require(len(header) == 24 and header.startswith(b"\x89PNG\r\n\x1a\n")
                    and struct.unpack_from(">II", header, 16) == size, f"{url} must be a {size} PNG")

    def handle_data(self, data):
        require(not re.search(r"</?a(?:\s|>)", data, re.I), f"{self.url} visible HTML anchor in text")
        if "folioink-setup.bin" in data:
            self.setup_links.append(self.current_link)

    def handle_endtag(self, tag):
        if tag == "a":
            self.current_link = None

    def handle_starttag(self, tag, attrs):
        attr = dict(attrs)
        if "data-targets" in attr:
            self.targets = json.loads(attr["data-targets"])
        if anchor := attr.get("id"):
            require(anchor not in self.ids, f"{self.url} duplicate id {anchor}")
            self.ids.add(anchor)
        if tag == "html":
            self.language = attr.get("lang")
        if tag == "img":
            require("alt" in attr, f"{self.url} missing image alt text")
            if "data-view" in attr:
                name = attr["data-view"]
                require(name in SCREENS, f"{self.url} unknown screen {name}")
                require(("hidden" in attr) == bool(self.screens), f"{self.url} wrong initial screen visibility")
                require(attr["alt"] and attr.get("data-label"), f"{self.url} missing label for {name}")
                asset = f"{SITE}assets/{self.language}/{name}.png"
                encoded = base64.b64encode(check_resource(asset).read_bytes()).decode("ascii")
                require(attr.get("src") == "data:image/png;base64," + encoded,
                        f"{self.url} must embed the matching {name} PNG")
                self.resources.add(asset)
                self.screens.append(name)
                return
        if tag == "meta" and attr.get("property") == "og:image":
            self.image = attr.get("content")
        if tag == "meta" and attr.get("name") == "twitter:image":
            self.twitter = attr.get("content")
        if tag == "link" and attr.get("rel") == "canonical":
            self.canonical = attr.get("href")
        elif tag == "link" and attr.get("rel") == "alternate":
            self.alternates[attr["hreflang"]] = attr["href"]
        elif tag == "a":
            self.current_link = urljoin(self.url, attr["href"])
            self.links.add(self.current_link)
        elif "src" in attr or "href" in attr:
            self.resources.add(urljoin(self.url, attr.get("src") or attr["href"]))


def check_resource(url):
    require(url.startswith(SITE), f"Resource outside the site: {url}")
    path = (ROOT / unquote(urlsplit(url[len(SITE):]).path)).resolve()
    require(path.is_relative_to(ROOT) and path.is_file() and path.stat().st_size, f"Missing asset: {url}")
    return path


def main():
    for path in ROOT.rglob("*"):
        require(not path.is_symlink(), f"Unexpected symlink in site: {path}")
    pages = {SITE + path: Page(code, path) for code, path in LOCALES.items()}
    for code, path in LOCALES.items():
        directory = path + "install/"
        pages[SITE + directory] = Page(code, directory, installer=True)
    for name in ("ui.mjs", "verify.mjs", "flash.mjs", "pin.json", "pin-x4.json", "vendor/esp.mjs", "vendor/LICENSES.txt"):
        check_resource(SITE + "install/" + name)
    for module, deps in (("ui.mjs", ("flash.mjs", "verify.mjs")), ("flash.mjs", ("verify.mjs",)),
                         ("verify.mjs", ("pin.json", "pin-x4.json"))):
        content = (ROOT / "install" / module).read_text(encoding="utf-8")
        for dep in deps:
            revision = hashlib.sha256((ROOT / "install" / dep).read_bytes()).hexdigest()[:12]
            require(f'"./{dep}?v={revision}"' in content, f"{module} stale {dep} import")
    for path in (ROOT / "install").rglob("*"):
        require(not path.name.endswith(".test.mjs"), f"Unexpected test file in installer: {path}")
    for name in IMAGES:
        snapshots = {(ROOT / "assets" / code / f"{name}.png").read_bytes() for code in LOCALES}
        require(len(snapshots) == len(LOCALES), f"{name}.png is repeated across languages")
    sitemap = ElementTree.parse(ROOT / "sitemap.xml")
    require({item.text for item in sitemap.findall(".//{*}loc")} == set(pages), "Unexpected sitemap URLs")
    for page in pages.values():
        for link in page.links:
            require(link.startswith("https://"), f"{page.url} invalid URL {link}")
            if link.startswith(SITE + "assets/"):
                check_resource(link)
            elif link.startswith(SITE):
                url, _, anchor = link.partition("#")
                require(url in pages and (not anchor or anchor in pages[url].ids), f"{page.url} broken link {link}")
            elif link.startswith(REPOSITORY):
                target = unquote(urlsplit(link[len(REPOSITORY):]).path)
                require((ROOT.parent / target).is_file(), f"{page.url} missing guide {target}")
            elif link.startswith("https://mak-alex.github.io/"):
                require(link.startswith(FOLIOWAKE), f"{page.url} link escapes /folioink/: {link}")
        for url in page.resources:
            check_resource(url)
    for css in ROOT.rglob("*.css"):
        for resource in re.findall(r"""url\(\s*["']?([^"')\s]+)""", css.read_text(encoding="utf-8")):
            if not resource.startswith(("data:", "#")):
                check_resource(urljoin(SITE + css.relative_to(ROOT).as_posix(), resource))
    print(f"Validated {len(pages)} localized pages, links, assets and sitemap at {SITE}")


if __name__ == "__main__":
    main()

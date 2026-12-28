"""Check the rendered GitHub Pages artifact offline at its deployed subpath."""

import re
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parents[1] / "_site"
SITE = "https://mak-alex.github.io/femto/"
FOLIOWAKE = "https://mak-alex.github.io/foliowake/"
REPOSITORY = "https://github.com/mak-alex/femto/blob/main/"
LOCALES = {"en": "", "ru": "ru/", "kk": "kk/"}


def require(condition, message):
    if not condition:
        raise SystemExit(message)


class Page(HTMLParser):
    def __init__(self, locale, directory):
        super().__init__()
        self.url = SITE + directory
        self.ids = set()
        self.links = set()
        self.resources = set()
        self.alternates = {}
        self.canonical = self.language = self.image = None
        self.feed((ROOT / directory / "index.html").read_text(encoding="utf-8"))
        self.close()
        require(self.language == locale, f"{self.url} has the wrong html language")
        require(self.canonical == self.url, f"{self.url} has a broken canonical URL")
        require(self.image, f"{self.url} has no social preview image")
        self.resources.add(self.image)
        for code, path in LOCALES.items():
            require(self.alternates.get(code) == SITE + path, f"{self.url} missing alternate {code}")
        require("foliowake" in self.ids, f"{self.url} missing anchor for links from FolioWake")
        require(FOLIOWAKE + directory + "#picco" in self.links, f"{self.url} missing link to FolioWake")

    def handle_starttag(self, tag, attrs):
        attr = dict(attrs)
        if anchor := attr.get("id"):
            require(anchor not in self.ids, f"{self.url} duplicate id {anchor}")
            self.ids.add(anchor)
        if tag == "html":
            self.language = attr.get("lang")
        if tag == "img":
            require("alt" in attr, f"{self.url} missing image alt text")
        if tag == "meta" and attr.get("property") == "og:image":
            self.image = attr.get("content")
        if tag == "link" and attr.get("rel") == "canonical":
            self.canonical = attr.get("href")
        elif tag == "link" and attr.get("rel") == "alternate":
            self.alternates[attr["hreflang"]] = attr["href"]
        elif tag == "a":
            self.links.add(urljoin(self.url, attr["href"]))
        elif "src" in attr or "href" in attr:
            self.resources.add(urljoin(self.url, attr.get("src") or attr["href"]))


def check_resource(url):
    require(url.startswith(SITE), f"Resource outside the site: {url}")
    path = (ROOT / unquote(urlsplit(url[len(SITE):]).path)).resolve()
    require(path.is_relative_to(ROOT) and path.is_file() and path.stat().st_size, f"Missing asset: {url}")


def main():
    for path in ROOT.rglob("*"):
        require(not path.is_symlink(), f"Unexpected symlink in site: {path}")
    pages = {SITE + path: Page(code, path) for code, path in LOCALES.items()}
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
                require(link.startswith(FOLIOWAKE), f"{page.url} link escapes /femto/: {link}")
        for url in page.resources:
            check_resource(url)
    for css in ROOT.rglob("*.css"):
        for resource in re.findall(r"""url\(\s*["']?([^"')\s]+)""", css.read_text(encoding="utf-8")):
            if not resource.startswith(("data:", "#")):
                check_resource(urljoin(SITE + css.relative_to(ROOT).as_posix(), resource))
    print(f"Validated {len(pages)} localized pages, links, assets and sitemap at {SITE}")


if __name__ == "__main__":
    main()

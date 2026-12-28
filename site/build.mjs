// Static pages for a GitHub project site. No API calls or package install required.
import { copyFile, cp, mkdir, readFile, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";

const local = (path) => new URL(path, import.meta.url);
const out = (path) => local("../_site/" + path);
const site = "https://mak-alex.github.io/folioink/";
const repo = "https://github.com/mak-alex/folioink";
const docs = repo + "/blob/main/docs/";
const version = "0.3.1";
const serverVersion = "0.3.10";
const release = repo + "/releases/latest";
const setupLink = `<a href="${repo}/releases/tag/v0.3.0">folioink-setup.bin</a>`;
const serverRelease = "https://github.com/mak-alex/foliowake/releases/latest";
const screens = ["home", "library", "viy", "translations"];
const revisions = {};
const languages = {
  en: { name: "English", path: "", og: "en_US" },
  ru: { name: "Русский", path: "ru/", og: "ru_RU" },
  kk: { name: "Қазақша", path: "kk/", og: "kk_KZ" },
};
const paths = {
  down: '<path d="M12 3v12m-6-6 6 6 6-6M4 16v4h16v-4"/>',
  link: '<path d="M4 12h16m-6-6 6 6-6 6"/>',
  out: '<path d="M5 19 19 5m-11 0h11v11"/>',
  left: '<path d="m15 5-7 7 7 7"/>',
  right: '<path d="m9 5 7 7-7 7"/>',
  shelf: '<path d="M3 4h5v16H3zm5 2h4v14H8zm5-1 4 15 4-1-4-15zm-10 9h5"/>',
  font: '<path d="m2 19 6-15 6 15m-10-5h8m3-2c0-3 6-3 6 0v7m0-5c-8-1-7 9 0 4"/>',
  marker: '<path d="M5 4a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v17l-7-5-7 5zm4 4h6"/>',
  globe: '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>',
  up: '<path d="M12 20V4M5 11l7-7 7 7"/>',
};
const icon = (id) => `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[id]}</svg>`;
const escape = (value) => value.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

function render(locale, raw, frames) {
  const {path, og} = languages[locale];
  const root = path ? "../" : "./";
  const asset = (file) => root + "assets/" + (file.endsWith(".png") ? locale + "/" : "") + file;
  const guide = repo + "/wiki/" + locale.toUpperCase() + "-";
  const wiki = locale === "ru" ? repo + "/wiki/Home" : guide + "Home";
  const lang = Object.entries(languages);
  const canonical = site + path;
  const folio = "https://mak-alex.github.io/foliowake/" + path + "#picco";
  const t = JSON.parse(JSON.stringify(raw, (_, v) => typeof v === "string" ? escape(v) : v));
  const a = (href, text, glyph = "link") => `<a class="text-link" href="${href}">${text}${icon(glyph)}</a>`;
  const image = (name, alt) => `<a class="capture" href="${asset(name + ".png")}"><img loading="lazy" width="480" height="800" src="${asset(name + ".png")}" alt="${alt}"></a>`;
  const brand = `<a class="brand" href="#top"><img src="${asset("logo.svg")}" width="36" height="36" alt="">FolioInk</a>`;
  const schema = {
    "@context": "https://schema.org", "@type": "SoftwareSourceCode",
    name: "FolioInk", url: canonical, description: raw.description, inLanguage: locale,
    codeRepository: repo, programmingLanguage: "Rust", license: repo + "/blob/main/LICENSE",
    targetProduct: { "@type": "Product", name: "BOOX Picco" },
  };
  // The four small Picco frames travel with the page. The first remains visible without JS.
  const visual = screens.map((name, index) => `<img data-view="${name}" data-label="${t.screens[index]}" width="480" height="800" src="data:image/png;base64,${frames[name]}" alt="${t.alts[index]}"${index ? " hidden" : ' fetchpriority="high"'}>`).join("\n");
  const tools = ["navigation.md#reading-controls", "typography.md#text-style", "koreader-sync.md"];
  const guides = [docs + "development.md#reader-and-simulator", guide + "Installation", guide + "Installation"];
  return `<!doctype html>
<html lang="${locale}" id="top">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${t.title}</title>
  <meta name="description" content="${t.description}">
  <meta name="theme-color" content="#f8f4ed">
  <link rel="canonical" href="${canonical}">
  ${lang.map(([code, value]) => `<link rel="alternate" hreflang="${code}" href="${site + value.path}">`).join("\n  ")}
  <link rel="alternate" hreflang="x-default" href="${site}">
  <meta property="og:type" content="website">
  <meta property="og:site_name" content="FolioInk">
  <meta property="og:locale" content="${og}">
  <meta property="og:url" content="${canonical}">
  <meta property="og:title" content="${t.title}">
  <meta property="og:description" content="${t.description}">
  <meta property="og:image" content="${site}assets/${locale}/social.png">
  <meta property="og:image:type" content="image/png">
  <meta property="og:image:width" content="1200">
  <meta property="og:image:height" content="630">
  <meta property="og:image:alt" content="${t.socialAlt}">
  <meta name="twitter:card" content="summary_large_image">
  <meta name="twitter:image" content="${site}assets/${locale}/social.png">
  <meta name="twitter:image:alt" content="${t.socialAlt}">
  <link rel="icon" type="image/svg+xml" href="${asset("logo.svg")}">
  <link rel="stylesheet" href="${asset("styles.css")}?v=${revisions["styles.css"]}">
  <script type="application/ld+json">${JSON.stringify(schema).replaceAll("<","\\u003c")}</script>
  <script defer src="${asset("interactions.js")}?v=${revisions["interactions.js"]}"></script>
</head>
<body>
<a href="#main" class="skip">${t.skip}</a>
<header>
  <div class="container masthead">
    ${brand}
    <nav class="sections">
      <a href="#reader">${t.reader}</a>
      <a href="#foliowake">FolioWake</a>
      <a href="#games">${t.games}</a>
      <a href="#install">${t.install}</a>
      <a href="${repo}">GitHub ${icon("out")}</a>
    </nav>
    <nav class="languages" aria-label="${t.language}">
      ${icon("globe")}
      ${lang.map(([code, l]) => `<a href="${root + l.path}" lang="${code}" hreflang="${code}" data-language${code === locale ? ' aria-current="page"' : ""}>${l.name}</a>`).join("\n      ")}
    </nav>
  </div>
</header>
<main id="main">
  <section class="hero">
    <div class="container hero-inner">
      <div class="hero-copy">
        <p class="eyebrow">${t.eyebrow}</p>
        <h1>${t.heading} <em>${t.accent}</em></h1>
        <p class="intro">${t.intro}</p>
        <div class="actions">
          <a class="button" href="#install">${icon("down")}${t.download}</a>
          ${a("#foliowake","FolioInk + FolioWake")}
        </div>
      </div>
      <figure class="showcase" aria-label="${t.preview}">
        <div class="device"><div id="picco-display">${visual}</div></div>
        <figcaption hidden>
          <button type="button" aria-label="${t.previous}" aria-controls="picco-display" data-step="-1">${icon("left")}</button>
          <span role="status" aria-atomic="true">${t.screens[0]}</span>
          <button type="button" aria-label="${t.next}" aria-controls="picco-display" data-step="1">${icon("right")}</button>
        </figcaption>
      </figure>
    </div>
  </section>
  <section class="container block" id="reader">
    <p class="eyebrow">${t.readTag}</p>
    <h2>${t.readTitle}</h2>
    <div class="columns">
    ${t.features.map(([heading, text],i) => `<article>
      ${icon(["shelf","font","marker"][i])}
      <h3>${heading}</h3>
      <p>${text}</p>
      ${a(docs + tools[i], [t.readGuide,t.typography,t.sync][i])}
    </article>`).join("\n")}
    </div>
  </section>
  <section id="foliowake">
    <div class="container block spread">
      <div class="prose">
        <p class="eyebrow">FolioInk ${version} + FolioWake ${serverVersion}</p>
        <h2>${t.duet}</h2>
        <p>${t.share}</p>
        <p>${t.opds}</p>
        <p class="limits">${t.limits}</p>
        <div class="actions">
          <a class="button" href="${folio}">${t.folio}${icon("out")}</a>
          ${a(guide + "FolioWake",t.setup)}
          ${a(docs + "foliowake.md#" + t.opdsAnchor,t.opdsGuide)}
          ${a(serverRelease,t.getServer,"down")}
        </div>
      </div>
      <div class="pair">
        ${image("foliowake", t.catalogAlt)}
        ${image("footnote",t.noteAlt)}
      </div>
    </div>
  </section>
  <section id="games">
    <div class="container block spread">
      <div class="prose">
        <p class="eyebrow">${t.gameLabel}</p>
        <h2>${t.gameTitle}</h2>
        <p>${t.game}</p>
        <p>${t.editor}</p>
        <p class="limits">${t.versions}</p>
        <div class="actions">
          <a class="button" href="${release}/download/viy-black-book.fquest" title="${t.downloadAlt}">${icon("down")}${t.play}</a>
          ${a(guide + "Workshop",t.build)}
        </div>
      </div>
      <div class="builder">
        <a class="capture" href="${asset("workshop.png")}"><img src="${asset("workshop.png")}" width="1440" height="920" alt="${t.editorAlt}" loading="lazy"></a>
        ${image("viy",t.alts[2])}
      </div>
    </div>
  </section>
  <section id="install" class="container block spread">
    <div class="prose">
      <p class="eyebrow">BOOX Picco · v${version}</p>
      <h2>${t.start}</h2>
      <p class="limits"><strong>${t.riskTitle}.</strong> ${t.risk}</p>
      <div class="actions">
        <a class="button" href="${release}">${icon("down")}${t.release} · v${version}</a>
        ${a(repo,t.source,"out")}
      </div>
    </div>
    <ol>${t.steps.map(([title, text, guide], i) => `<li><h3>${title}</h3><p>${text.replace("folioink-setup.bin", setupLink)}</p>${a(guides[i],guide)}</li>`).join("\n")}</ol>
  </section>
</main>
<footer>
  <div class="container">
    ${brand}
    <p>${t.credits} <a href="https://github.com/eikopf/femto">eikopf/femto</a></p>
    <a href="${wiki}">${t.wiki}</a>
    <a href="${repo}/blob/main/CHANGELOG.md">${t.log}</a>
    <a href="${repo}">FolioInk · GitHub</a>
    <a href="https://github.com/mak-alex/foliowake">FolioWake · GitHub</a>
    <a href="#top">${t.top}${icon("up")}</a>
  </div>
</footer>
</body>
</html>
`;
}

await mkdir(out("assets"), { recursive: true });
for (const file of ["styles.css", "interactions.js", "logo.svg", "landscape.svg"]) {
  await copyFile(local(file), out("assets/" + file));
  revisions[file] = createHash("sha256").update(await readFile(local(file))).digest("hex").slice(0, 12);
}
await cp(local("fonts"), out("assets/fonts"), { recursive: true });
for (const [locale, {path}] of Object.entries(languages)) {
  const folder = "assets/" + locale + "/";
  const frames = {};
  await mkdir(out(folder), { recursive: true });
  for (const screen of [...screens, "workshop", "footnote", "foliowake", "social"]) {
    const source = local("screens/" + locale + "/" + screen + ".png");
    await copyFile(source, out(folder + screen + ".png"));
    if (screens.includes(screen)) frames[screen] = await readFile(source, "base64");
  }
  await mkdir(out(path), { recursive: true });
  const text = JSON.parse(await readFile(local("locales/" + locale + ".json"), "utf8"));
  await writeFile(out(path + "index.html"), render(locale, text, frames));
}
const entries = Object.values(languages).map(({path}) => `  <url><loc>${site + path}</loc></url>`);
await writeFile(out("sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${entries.join("\n")}
</urlset>
`);
await writeFile(out(".nojekyll"), "");

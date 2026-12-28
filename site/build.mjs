// Static pages for a GitHub project site. No API calls or package install required.
import { copyFile, cp, mkdir, readFile, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";

const local = (path) => new URL(path, import.meta.url);
const out = (path) => local("../_site/" + path);
const site = "https://mak-alex.github.io/folioink/";
const repo = "https://github.com/mak-alex/folioink";
const docs = repo + "/blob/main/docs/";
const pin = JSON.parse(await readFile(local("install/pin.json"), "utf8"));
if (!/^folioink-\d+\.\d+\.\d+$/.test(pin.version)) throw new Error("Expected a stable Picco release");
const version = pin.version.slice("folioink-".length);
const x4 = JSON.parse(await readFile(local("install/pin-x4.json"), "utf8"));
if (x4.version !== x4.release_tag || !/^x4-preview-[1-9]\d*$/.test(x4.release_tag)) throw new Error("Expected an X4 preview release");
const preview = "Preview " + x4.release_tag.split("-").at(-1);
const x4Release = repo + "/releases/tag/" + x4.release_tag;
const serverVersion = "0.3.10+";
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
  usb: '<path d="M12 18V4m-3 3 3-4 3 4M6 10v3l6 4m0-3 6-4V7"/><circle cx="6" cy="9" r="1.5"/><circle cx="12" cy="20" r="2"/><path d="M16.5 4h3v3h-3z"/>',
  check: '<path d="m5 12 5 5L20 7"/>',
  lock: '<rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3m-4 5v2"/>',
  alert: '<path d="m10 4-8 14q-1 2 2 2h16q3 0 2-2L14 4q-2-3-4 0Zm2 5v4m0 3v.2"/>',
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

function render(locale, raw, frames, installer = false) {
  const {path, og} = languages[locale];
  const suffix = installer ? "install/" : "";
  const root = (path ? "../" : "") + (installer ? "../" : "") || "./";
  const home = installer ? "../" : "";
  const asset = (file) => root + "assets/" + (file.endsWith(".png") ? locale + "/" : "") + file;
  const guideSection = {en: "english", ru: "русский", kk: "қазақша"}[locale];
  const guide = repo + "/wiki/" + locale.toUpperCase() + "-";
  const wiki = locale === "ru" ? repo + "/wiki/Home" : guide + "Home";
  const lang = Object.entries(languages);
  const canonical = site + path + suffix;
  const folio = "https://mak-alex.github.io/foliowake/" + path + "#picco";
  const t = JSON.parse(JSON.stringify(raw, (_, v) => typeof v === "string" ? escape(v) : v));
  const a = (href, text, glyph = "link") => `<a class="text-link" href="${href}">${text}${icon(glyph)}</a>`;
  if (installer) {
    t.title = t.usb.pageTitle;
    t.description = t.usb.description;
  }
  const image = (name, alt) => `<a class="capture" href="${asset(name + ".png")}"><img loading="lazy" width="480" height="800" src="${asset(name + ".png")}" alt="${alt}"></a>`;
  const brand = `<a class="brand" href="${home || "#top"}"><img src="${asset("logo.svg")}" width="36" height="36" alt="">FolioInk</a>`;
  const schema = {
    "@context": "https://schema.org", "@type": "SoftwareSourceCode",
    name: "FolioInk", url: canonical, description: installer ? raw.usb.description : raw.description, inLanguage: locale,
    codeRepository: repo, programmingLanguage: "Rust", license: repo + "/blob/main/LICENSE",
    targetProduct: ["BOOX Picco", "Xteink X4"].map(name => ({ "@type": "Product", name })),
  };
  // The four small Picco frames travel with the page. The first remains visible without JS.
  const visual = screens.map((name, index) => `<img data-view="${name}" data-label="${t.screens[index]}" width="480" height="800" src="data:image/png;base64,${frames[name]}" alt="${t.alts[index]}"${index ? " hidden" : ' fetchpriority="high"'}>`).join("\n");
  const tools = ["navigation.md#reading-controls", "typography.md#text-style", "koreader-sync.md"];
  const guides = [docs + "development.md#reader-and-simulator", guide + "Installation", guide + "Installation"];
  return `<!doctype html>
<html lang="${locale}" id="top">
<head>
  <meta charset="utf-8">
  ${installer ? `<meta http-equiv="Content-Security-Policy" content="default-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'">
  <meta name="referrer" content="no-referrer">` : ""}
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${t.title}</title>
  <meta name="description" content="${t.description}">
  <meta name="theme-color" content="#f8f4ed">
  <link rel="canonical" href="${canonical}">
  ${lang.map(([code, value]) => `<link rel="alternate" hreflang="${code}" href="${site + value.path + suffix}">`).join("\n  ")}
  <link rel="alternate" hreflang="x-default" href="${site + suffix}">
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
  ${installer ? `<link rel="stylesheet" href="${asset("install.css")}?v=${revisions["install.css"]}">
  <script type="module" src="${root}install/ui.mjs?v=${revisions["ui.mjs"]}"></script>` : `<script defer src="${asset("interactions.js")}?v=${revisions["interactions.js"]}"></script>`}
</head>
<body${installer ? ' id="x4"' : ""}>
<a href="#main" class="skip">${t.skip}</a>
<header>
  <div class="container masthead">
    ${brand}
    <nav class="sections">
      <a href="${home}#reader">${t.reader}</a>
      <a href="${home}#x4">X4</a>
      <a href="${home}#foliowake">FolioWake</a>
      <a href="${home}#games">${t.games}</a>
      <a href="${home}#install">${t.install}</a>
      <a href="${repo}">GitHub ${icon("out")}</a>
    </nav>
    <nav class="languages" aria-label="${t.language}">
      ${icon("globe")}
      ${lang.map(([code, l]) => `<a href="${root + l.path + suffix}" lang="${code}" hreflang="${code}" data-language${code === locale ? ' aria-current="page"' : ""}>${l.name}</a>`).join("\n      ")}
    </nav>
  </div>
</header>
<main id="main">
  ${installer ? installPage({ guideSection, t, raw, guide, asset, a }) : `<section class="hero">
    <div class="container hero-inner">
      <div class="hero-copy">
        <p class="eyebrow">${t.eyebrow}</p>
        <h1>${t.heading} <em>${t.accent}</em></h1>
        <p class="intro">${t.intro}</p>
        <div class="actions">
          <a class="button" href="install/">${icon("usb")}${t.usb.launch}</a>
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
    <p class="eyebrow">BOOX Picco · ${t.readTag}</p>
    <h2>${t.readTitle}</h2>
    <div class="home-tip">
      <p><strong>FolioInk ${version}</strong> · ${t.homeTip}</p>
      ${a(docs + "home.md#" + guideSection, t.homeGuide)}
    </div>
    <div class="columns">
    ${t.features.map(([heading, text],i) => `<article>
      ${icon(["shelf","font","marker"][i])}
      <h3>${heading}</h3>
      <p>${text}</p>
      ${a(docs + tools[i], [t.readGuide,t.typography,t.sync][i])}
    </article>`).join("\n")}
    </div>
  </section>
  <section id="x4" class="container block spread">
    <div class="prose">
      <p class="eyebrow">Xteink X4 · ${preview}</p>
      <h2>${t.x4.title}</h2>
      <p>${t.x4.controls}</p>
      <p>${t.x4.power}</p>
      <p>${t.x4.display}</p>
      <p class="limits">${t.x4.limits}</p>
      <div class="actions">
        <a class="button" href="install/#x4">${icon("usb")}${t.x4.install}</a>
        ${a(x4Release, t.release + " · " + preview, "down")}
      </div>
    </div>
    <div class="pair">
      ${image("x4", t.x4.homeAlt)}
      ${image("x4-sleep", t.x4.sleepAlt)}
    </div>
  </section>
  <section id="foliowake">
    <div class="container block spread">
      <div class="prose">
        <p class="eyebrow">Picco · FolioInk ${version} + FolioWake ${serverVersion}</p>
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
        <p class="eyebrow">BOOX Picco · ${t.gameLabel}</p>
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
        <a class="button" href="install/">${icon("usb")}${t.usb.launch}</a>
        ${a(release, t.release + " · v" + version, "down")}
        ${a(repo,t.source,"out")}
      </div>
    </div>
    <ol>${t.steps.map(([title, text, guide], i) => `<li><h3>${title}</h3><p>${text.replace("folioink-setup.bin", setupLink)}</p>${a(guides[i],guide)}</li>`).join("\n")}</ol>
  </section>`}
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

function installPage({ guideSection, t, raw, guide, asset, a }) {
  const u = t.usb;
  const m = u.messages;
  const notes = repo + "/releases/tag/v" + version;
  const target = ({version, sha256, chip, release_tag}) => ({version, sha256, chip, release_tag});
  const expected = escape(JSON.stringify({picco: target(pin), x4: target(x4)}));
  const readerIcon = (buttons) => `<svg width="23" height="33" viewBox="0 0 24 34" stroke="currentColor" stroke-width="1.6" fill="none" aria-hidden="true">
    <rect x="2" y="1" width="20" height="32" rx="${buttons ? 2 : 4}"/>
    <path d="M5 5h14v20H5zM8 10h8m-8 4h8m-8 4h5"/>
    ${buttons ? '<path d="M5 29h3m2 0h4m2 0h3"/>' : '<circle cx="12" cy="29" r=".85"/>'}
  </svg>`;
  const models = [
    ["picco", "BOOX Picco", u.stable + " · v" + version],
    ["x4", "Xteink X4", preview + " · SSD1677"],
  ];
  return `<div class="usb-wrap" data-model="picco" data-targets="${expected}">
    <div class="container usb-layout">
      <div class="usb-intro">
        <p class="eyebrow">${icon("usb")}${u.launch}</p>
        <h1>${u.title.replace("FolioInk", "<em>FolioInk</em>")}</h1>
        <fieldset class="usb-models">
          <legend>${u.model}</legend>
          ${models.map(([key, name, build]) => `<label>
            <input type="radio" name="model" autocomplete="off" value="${key}" ${key === "picco" ? "checked" : ""} disabled>
            ${readerIcon(key === "x4")}<span>${name}<small>${build}</small></span>
          </label>`).join("\n          ")}
        </fieldset>
        <div class="usb-scene" aria-hidden="true">
          <div class="device">
            <div id="picco-display"><img width="480" height="800" src="${asset("home.png")}" alt=""><img width="480" height="800" src="${asset("x4.png")}" alt=""></div>
          </div>
        </div>
      </div>
      <section class="usb-panel" aria-labelledby="usb-title">
        <ol class="usb-steps">
          ${u.steps.map((step, index) => `<li${index === 0 ? ' aria-current="step"' : ""}><span>${index + 1}${icon("check")}</span>${step}</li>`).join("\n          ")}
        </ol>
        <div class="usb-content">
          <h2 id="usb-title" tabindex="-1">${m.ready}</h2>
          <p id="usb-info">${m.prepare}</p>
          <p id="usb-warning" aria-live="polite">${icon("alert")}<span>${m.risk}</span></p>
          <p id="usb-status" role="status" aria-atomic="true"></p>
          <p id="usb-error" role="alert" hidden></p>
          <div id="usb-progress" hidden>
            <progress max="100" aria-labelledby="usb-status"></progress>
            <span></span>
          </div>
          <div id="usb-save" hidden>
            <button class="text-link" id="usb-download" type="button">${icon("down")}${u.save}</button>
            <details>
              <summary>SHA-256</summary>
              <code id="usb-digest"></code>
            </details>
          </div>
          <label class="usb-choice" hidden><input type="checkbox" id="usb-saved" autocomplete="off">${u.saved}</label>
          <label class="usb-choice" hidden><input type="checkbox" id="usb-consent" autocomplete="off"><span id="usb-consent-label">${m.consent}</span></label>
          <div class="actions usb-actions">
            <button id="usb-go" type="button" class="button" disabled>${icon("usb")}<span>${m.connectButton}</span></button>
            <button id="usb-cancel" type="button" class="text-link" hidden>${u.cancel}</button>
          </div>
          <p id="usb-manual">${a(guide + "Installation", u.manual)}</p>
          <p id="usb-x4" hidden>${u.x4Info}<br>${a(docs + "usb-install.md#" + guideSection, u.x4Guide)}</p>
          <noscript><p>${u.noJS}</p></noscript>
        </div>
        <p class="usb-privacy">${icon("lock")}${u.private}</p>
      </section>
    </div>
  </div>
  <div class="container usb-help">
    <div>
      <h2>${u.other}</h2>
      <p>${a(notes, "Picco · v" + version, "down")}</p>
      <p>${a(x4Release, "Xteink X4 · " + preview, "down")}</p>
    </div>
    <div>
      <details id="usb-x4-help">
        <summary>Xteink X4 · ${preview} · ${u.x4Guide}</summary>
        <p>${t.x4.controls}</p>
        <p>${t.x4.power}</p>
        <p>${t.x4.display}</p>
        ${a(docs + "usb-install.md#" + guideSection, u.x4Guide)}
      </details>
      <details id="usb-picco-help" open>
        <summary>${u.otaTitle}</summary>
        <p>${u.ota}</p>
        ${a(docs + "home.md#" + guideSection, t.homeGuide)}
        <p>${u.legacy.replace("folioink-setup.bin", setupLink)}</p>
      </details>
      <details>
        <summary>${u.troubleTitle}</summary>
        <p>${u.trouble}</p>
        ${a(guide + "Installation", u.manual)}
      </details>
      <details>
        <summary>${u.detailsTitle}</summary>
        <p>${u.supported}</p>
        <p>folioink-picco.bin · ${pin.bytes.toLocaleString("en-US").replaceAll(",", " ")} B</p>
        <code>SHA-256 · ${pin.sha256}</code>
        <p>${u.x4Info}</p>
        <p>${escape(x4.image)} · ${escape(x4.release_tag)} · ${x4.bytes.toLocaleString("en-US").replaceAll(",", " ")} B</p>
        <code>SHA-256 · ${escape(x4.sha256)}</code>
      </details>
    </div>
  </div>
  <script type="application/json" id="usb-messages">${JSON.stringify(raw.usb.messages).replaceAll("<", "\\u003c")}</script>`;
}

await mkdir(out("assets"), { recursive: true });
for (const file of ["styles.css", "install.css", "interactions.js", "logo.svg", "landscape.svg"]) {
  await copyFile(local(file), out("assets/" + file));
  revisions[file] = createHash("sha256").update(await readFile(local(file))).digest("hex").slice(0, 12);
}
await cp(local("fonts"), out("assets/fonts"), { recursive: true });
// Keep tests, bundler inputs and tooling out of the published application.
await mkdir(out("install"), { recursive: true });
// Version the whole module graph. A new pin must also invalidate cached imports
// of the verifier, flasher and UI, even when their source text hasn't changed.
for (const file of ["pin.json", "pin-x4.json", "verify.mjs", "flash.mjs", "ui.mjs"]) {
  const source = await readFile(local("install/" + file), "utf8");
  const content = source.replace(/"\.\/([\w.-]+\.(?:mjs|json))"/g, (_, dep) => {
    if (!revisions[dep]) throw new Error("Unversioned installer dependency: " + dep);
    return `"./${dep}?v=${revisions[dep]}"`;
  });
  await writeFile(out("install/" + file), content);
  revisions[file] = createHash("sha256").update(content).digest("hex").slice(0, 12);
}
await cp(local("install/vendor"), out("install/vendor"), {
  recursive: true, filter: (file) => !/(?:^|[/\\.])tests?(?:[/\\.]|$)/i.test(file),
});
for (const [locale, {path}] of Object.entries(languages)) {
  const folder = "assets/" + locale + "/";
  const frames = {};
  await mkdir(out(folder), { recursive: true });
  for (const screen of [...screens, "workshop", "footnote", "foliowake", "social", "x4", "x4-sleep"]) {
    const source = local("screens/" + locale + "/" + screen + ".png");
    await copyFile(source, out(folder + screen + ".png"));
    if (screens.includes(screen)) frames[screen] = await readFile(source, "base64");
  }
  await mkdir(out(path), { recursive: true });
  const text = JSON.parse(await readFile(local("locales/" + locale + ".json"), "utf8"));
  await writeFile(out(path + "index.html"), render(locale, text, frames));
  await mkdir(out(path + "install"), { recursive: true });
  await writeFile(out(path + "install/index.html"), render(locale, text, frames, true));
}
const entries = Object.values(languages).flatMap(({path}) =>
  ["", "install/"].map(suffix => `  <url><loc>${site + path + suffix}</loc></url>`));
await writeFile(out("sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${entries.join("\n")}
</urlset>
`);
await writeFile(out(".nojekyll"), "");

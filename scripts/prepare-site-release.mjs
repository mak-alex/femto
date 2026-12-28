// Run after site/build.mjs. The checked-in pins select the exact tagged assets.
// To advance Picco, review the stable manifest, replace site/install/pin.json
// and run this script with the matching download directory. The experimental
// X4 uses a separate prerelease tag and pin, never the stable OTA channel.
//   node scripts/prepare-site-release.mjs [PICCO_DIR [X4_DIR]]
//   node scripts/prepare-site-release.mjs --check [--model x4] DIR [BACKUP]
// The offline check never copies, prints or uploads a backup.
import { mkdir, open, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import {
  MODELS, profile, parseManifest, readReleaseAsset, validateManifest, validateRelease, validateUpdate,
} from "../site/install/verify.mjs";

async function local(path, expected) {
  const file = await open(path, "r");
  try {
    const stat = await file.stat();
    if (!stat.isFile() || stat.size !== expected) throw new Error("Unexpected input size or type");
    const data = new Uint8Array(expected);
    let cursor = 0;
    while (cursor < expected) {
      const { bytesRead } = await file.read(data, cursor, expected - cursor, cursor);
      if (!bytesRead) throw new Error("Truncated input");
      cursor += bytesRead;
    }
    return data;
  } finally {
    await file.close();
  }
}

async function stage(model, dir, check, backup) {
  const { pin, flashBytes } = profile(model);
  validateManifest(pin, model);
  const tag = model === "picco" ? pin.version.replace(/^folioink-/, "v") : pin.release_tag;
  async function asset(name, expected) {
    if (dir) return local(resolve(dir, name), expected);
    const url = "https://github.com/mak-alex/folioink/releases/download/" + tag + "/" + name;
    return readReleaseAsset(await fetch(url, { signal: AbortSignal.timeout(90000) }), expected);
  }
  const manifestName = pin.image.replace(/\.bin$/, ".json");
  const canonical = Buffer.from(JSON.stringify(pin, null, 2) + "\n");
  const raw = await asset(manifestName, canonical.length).catch(error => {
    // The local X4 build exports only a .bin. Its published prerelease must
    // also contain an exact copy of pin-x4.json named folioink-x4.json.
    if (dir && model === "x4" && error.code === "ENOENT") return canonical;
    throw error;
  });
  const manifest = parseManifest(raw, model);
  const image = await asset(pin.image, pin.bytes);
  if (backup) {
    const plan = await validateUpdate(await local(backup, flashBytes), image, manifest, model);
    console.log("Local backup matches", model, "application offset 0x" + plan.offset.toString(16));
  } else {
    await validateRelease(image, manifest, model);
  }
  console.log("Verified", pin.version, pin.bytes, pin.sha256);
  if (check) return;
  const output = new URL("../_site/install/", import.meta.url);
  await mkdir(output, { recursive: true });
  await writeFile(new URL(manifestName, output), raw);
  await writeFile(new URL(pin.image, output), image);
}

async function main() {
  const { values: { check, model }, positionals: paths } = parseArgs({
    options: { check: { type: "boolean" }, model: { type: "string" } }, allowPositionals: true,
  });
  if (check) {
    if (paths.length < 1 || paths.length > 2 || !paths[0]) throw new Error("--check requires DIR [BACKUP]");
    return stage(model ?? "picco", paths[0], true, paths[1]);
  }
  const models = model ? [model] : MODELS;
  if (paths.length > models.length || paths.some(path => !path)) throw new Error("Expected one directory per model");
  for (const [index, id] of models.entries()) {
    if (!paths.length || paths[index]) await stage(id, paths[index], false);
  }
}

main().catch(error => {
  // Node fs errors contain the full local path, potentially a private filename.
  console.error("Cannot prepare installer assets:", error.path ? error.code : error.message);
  process.exitCode = 1;
});

// All flash dumps here are synthetic. No serial port, owned backup or network.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, existsSync } from "node:fs";
import test from "node:test";
import { backup, image } from "./fixtures.test.mjs";
import {
  APP_BYTES, APP_OFFSET, FLASH_BYTES, PIN, loadFirmware, parseManifest, profile,
  validateBackup, validateManifest, validateReadback, validateRelease, validateUpdate,
} from "./verify.mjs";

const hash = (data, algorithm = "sha256") => createHash(algorithm).update(data).digest();
const table = 0x8000;
const recovery = 0x20000;
const code = "firmware_invalid";
const raw = readFileSync(new URL("./pin.json", import.meta.url));
const assets = new URL("../../_site/install/", import.meta.url);
const staged = name => readFileSync(new URL(name, assets));

test("only the exact stable manifest is accepted", () => {
  assert.deepEqual(parseManifest(raw), PIN);
  assert.ok(Object.isFrozen(PIN));
  assert.equal(profile().pin, PIN);
  assert.throws(() => profile("other"), { code });
  for (const key of Object.keys(PIN)) {
    const missing = { ...PIN };
    delete missing[key];
    assert.throws(() => validateManifest(missing), { code });
    assert.throws(() => validateManifest({ ...PIN, [key]: null }), { code });
  }
  for (const bad of [null, true, [], { ...PIN, extra: true }, { ...PIN, image: "../other.bin" },
    { ...PIN, sha256: "0".repeat(64) }, { ...PIN, bytes: String(PIN.bytes) }, { ...PIN, chip: "esp32c3" }]) {
    assert.throws(() => validateManifest(bad), { code });
  }
  assert.throws(() => parseManifest(Buffer.from('{"bytes":7,' + raw.subarray(1))), { code });
  assert.throws(() => parseManifest(raw.subarray(1)), { code });
});

test("full flash, exact stock table, valid loader, recovery and application", async () => {
  const flash = backup();
  const reject = data => assert.rejects(validateBackup(data), { code: "backup_invalid" });
  const digest = hash(flash).toString("hex");
  assert.deepEqual(await validateBackup(flash), {
    version: "existing-app", bytes: FLASH_BYTES, offset: APP_OFFSET, sha256: digest,
  });
  await reject(flash.subarray(1));
  await reject(new Uint8Array(FLASH_BYTES + 1));
  await reject(flash.buffer);
  for (const offset of [table, table + 208, table + 4095, 0, recovery, APP_OFFSET]) {
    flash[offset] ^= 1;
    await reject(flash);
    flash[offset] ^= 1;
  }
  for (const field of [1, 12, 23, 28, 32, 288, 303, 335]) {
    const old = flash[APP_OFFSET + field];
    flash[APP_OFFSET + field] ^= 0xff;
    await reject(flash);
    flash[APP_OFFSET + field] = old;
  }
  assert.equal(hash(flash).toString("hex"), digest);
  // An internally valid MD5 is insufficient for a moved slot or extra flags.
  flash[table + 3 * 32 + 6] ^= 1;
  hash(flash.subarray(table, table + 192), "md5").copy(flash, table + 208);
  await reject(flash);
});

test("damaged, unpinned or wrong-chip images and unknown devices fail closed", async () => {
  await assert.rejects(validateRelease(image(PIN.version), PIN), { code });
  await assert.rejects(validateRelease(Buffer.alloc(PIN.bytes), PIN), { code });
  await assert.rejects(validateRelease(image("x4", 5), PIN, "other"), { code });
  await assert.rejects(validateBackup(new Uint8Array(), "other"), { code });
});

test("bounded same-origin loader rejects missing, redirected, oversized or malformed files", async t => {
  let reply;
  t.mock.method(globalThis, "fetch", async (url, options) => {
    assert.equal(url.href, new URL("./folioink-picco.json", import.meta.url).href);
    assert.equal(options.redirect, "error");
    assert.equal(options.mode, "same-origin");
    assert.equal(options.credentials, "omit");
    assert.equal(options.cache, "no-store");
    return reply;
  });
  for (const status of [302, 404, 206]) {
    reply = new Response(null, { status });
    await assert.rejects(loadFirmware(), { code: "firmware_fetch" });
  }
  for (const bad of [Buffer.from("{}"), Buffer.alloc(raw.length), Buffer.alloc(raw.length + 1)]) {
    reply = new Response(bad);
    await assert.rejects(loadFirmware(), { code });
  }
});

const skip = !process.env.FOLIOINK_TEST_SITE_RELEASE && !existsSync(new URL(PIN.image, assets))
  && "Stage the pinned release with scripts/prepare-site-release.mjs first";

test("published application, sector padding and complete readback", { skip }, async t => {
  const requests = [];
  t.mock.method(globalThis, "fetch", async url => {
    requests.push(url.href);
    return new Response(staged(url.pathname.split("/").pop()));
  });
  const { image, manifest } = await loadFirmware({ model: "picco" });
  assert.deepEqual(requests, ["folioink-picco.json", PIN.image].map(name => new URL(name, import.meta.url).href));
  assert.deepEqual(manifest, PIN);
  assert.equal(image.length, PIN.bytes);
  const flash = backup();
  const plan = await validateUpdate(flash, image, manifest);
  assert.equal(plan.offset, APP_OFFSET);
  assert.equal(plan.eraseBytes, Math.ceil(PIN.bytes / 4096) * 4096);
  assert.ok(plan.eraseBytes <= APP_BYTES);
  const verified = Buffer.from(flash);
  verified.fill(0xff, APP_OFFSET, APP_OFFSET + plan.eraseBytes);
  verified.set(image, APP_OFFSET);
  const verify = data => validateReadback(flash, image, manifest, data);
  assert.equal((await verify(verified)).sha256, hash(verified).toString("hex"));
  for (const offset of [0, APP_OFFSET - 1, APP_OFFSET, APP_OFFSET + PIN.bytes - 1, APP_OFFSET + PIN.bytes,
    APP_OFFSET + plan.eraseBytes - 1, APP_OFFSET + plan.eraseBytes, FLASH_BYTES - 1]) {
    verified[offset] ^= 1;
    await assert.rejects(verify(verified), { code: "readback_mismatch" });
    verified[offset] ^= 1;
  }
  await assert.rejects(verify(verified.subarray(1)), { code: "readback_mismatch" });
  image[7] ^= 1;
  // Even a structurally valid image with a recalculated ESP trailer is not the release.
  image.set(hash(image.subarray(0, -32)), image.length - 32);
  await assert.rejects(validateRelease(image, manifest), /Firmware SHA-256 mismatch/);
});

test("X4 requires the observed 16 MiB table, both applications and two committed OTA entries", async () => {
  const flash = backup("x4");
  const check = () => validateBackup(flash, "x4");
  const rejected = { code: "backup_invalid" };
  const slot0 = await check();
  assert.equal(slot0.offset, 0x10000);
  assert.equal(slot0.version, "active");
  assert.throws(() => validateManifest(PIN, "x4"), { code });
  assert.throws(() => validateManifest(profile("x4").pin, "picco"), { code });
  await assert.rejects(validateBackup(flash, "picco"), rejected);
  await assert.rejects(validateBackup(backup(), "x4"), rejected);
  for (const pos of [0, 12, table, table + 208, 0x10000, 0x65000c,
    0xe000, 0xe018, 0xe01c, 0xf000, 0xf018, 0xf01c]) {
    flash[pos] ^= 1;
    await assert.rejects(check(), rejected);
    flash[pos] ^= 1;
  }
  flash.copy(flash, 0xf000, 0xe000, 0xe020);
  await assert.rejects(check(), /Ambiguous/);
  flash.writeUInt32LE(4, 0xf000);
  flash.writeUInt32LE(0x709d68a8, 0xf01c);
  const slot1 = await check();
  assert.equal(slot1.offset, 0x650000);
  assert.equal(slot1.version, "alternate");
  flash.fill(0xff, 0xe000, 0x10000);
  await assert.rejects(check(), rejected);
});

const skipX4 = !process.env.FOLIOINK_TEST_SITE_RELEASE && !existsSync(new URL(profile("x4").pin.image, assets))
  && "Stage the X4 preview first";

test("X4 preview writes only the active slot and preserves OTA selection", { skip: skipX4 }, async t => {
  t.mock.method(globalThis, "fetch", async url => new Response(staged(url.pathname.split("/").pop())));
  const { image, manifest } = await loadFirmware({ model: "x4" });
  assert.match(manifest.version, /^x4-preview-[1-9]\d*$/);
  assert.equal(manifest.version, manifest.release_tag);
  await assert.rejects(validateRelease(image, PIN, "picco"), { code });
  const flash = backup("x4");
  for (const slot of [0x10000, 0x650000]) {
    if (slot === 0x650000) {
      flash.writeUInt32LE(4, 0xf000);
      flash.writeUInt32LE(0x709d68a8, 0xf01c);
    }
    const plan = await validateUpdate(flash, image, manifest, "x4");
    assert.equal(plan.offset, slot);
    assert.equal(plan.bytes, image.length);
    const result = Buffer.from(flash);
    result.fill(0xff, slot, slot + plan.eraseBytes);
    result.set(image, slot);
    const verify = () => validateReadback(flash, image, manifest, result, "x4");
    assert.equal((await verify()).sha256, hash(result).toString("hex"));
    for (const pos of [0xe000, 0xf000, 0x10000, 0x650000, slot + plan.eraseBytes]) {
      result[pos] ^= 1;
      await assert.rejects(verify(), { code: "readback_mismatch" });
      result[pos] ^= 1;
    }
  }
  image[80] ^= 1;
  await assert.rejects(validateRelease(image, manifest, "x4"), /Wrong ESP application project/);
});

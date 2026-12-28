// The reviewed release manifest is the trust anchor. Never trust a URL, flash
// offset, length or digest supplied by a downloaded manifest or by the device.
import pin from "./pin.json" with { type: "json" };
import x4 from "./pin-x4.json" with { type: "json" };

export const PIN = Object.freeze(pin);
export const FLASH_BYTES = 0x1000000;
export const APP_OFFSET = 0xe0000;
export const APP_BYTES = 0xe70000;
const SECTOR = 4096;
const TABLE = 0x8000;

// The exact ESP-IDF table sectors include their MD5 records and erased padding.
// Rebuilt independently in the Node tests. Reject even an otherwise valid
// partition table if any record differs from the inspected model.
const profiles = {
  picco: Object.freeze({
    pin: PIN, flashBytes: FLASH_BYTES, chip: 9, appBytes: APP_BYTES,
    appOffset: APP_OFFSET, appOffsets: Object.freeze([APP_OFFSET]),
    tableSHA256: "b6a38bf1ae879646667da7e47dcef6855ff4bc9ef107b87e5a745795ea3182ac",
  }),
  // One observed original X4 (CrossInk, ESP32-C3). No other layout is inferred.
  x4: Object.freeze({
    pin: Object.freeze(x4), flashBytes: 0x1000000, chip: 5, appBytes: 0x640000,
    appOffsets: Object.freeze([0x10000, 0x650000]),
    tableSHA256: "9af3af2b74e944337ba85f2b0027ee80df160579a1ab746ba0f95853f618cd60",
  }),
};
export const MODELS = Object.freeze(Object.keys(profiles));

export function profile(model = "picco") {
  requireValid(MODELS.includes(model), "firmware_invalid", "Unsupported model");
  return profiles[model];
}

function canonical(pin) {
  return new TextEncoder().encode(JSON.stringify(pin, null, 2) + "\n");
}

function requireValid(condition, code, reason) {
  if (!condition) throw Object.assign(new Error(reason), { code });
}

function bytesOfSize(data, length) {
  return data instanceof Uint8Array && data.buffer instanceof ArrayBuffer && data.length === length;
}

function equal(left, right) {
  if (left.length !== right.length) return false;
  for (let i = 0; i < left.length; i++) {
    if (left[i] !== right[i]) return false;
  }
  return true;
}

async function digest(data) {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", data));
}

async function sha256(data) {
  return Array.from(await digest(data), n => n.toString(16).padStart(2, "0")).join("");
}

export function validateManifest(manifest, model = "picco") {
  const { pin, appBytes } = profile(model);
  const code = "firmware_invalid";
  requireValid(/^[0-9a-f]{64}$/.test(pin.sha256) && Number.isSafeInteger(pin.bytes) &&
    pin.bytes > 0 && pin.bytes <= appBytes, code, "Invalid firmware length or digest in pin");
  if (model === "picco") {
    requireValid(pin.image === "folioink-picco.bin" && pin.chip === "esp32s3" &&
      /^folioink-(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/.test(pin.version) &&
      pin.reference_app_offset === "0xE0000" && pin.reference_app_size === "0xE70000",
      code, "Invalid Picco release pin");
  } else {
    requireValid(pin.image === "folioink-x4.bin" && pin.chip === "esp32c3" &&
      pin.project === "folioink-x4" && /^x4-preview-[1-9]\d*$/.test(pin.release_tag) &&
      pin.version === pin.release_tag && pin.reference_app_size === "0x640000",
      code, "Invalid X4 preview pin");
  }
  const keys = Object.keys(pin);
  requireValid(manifest && Object.getPrototypeOf(manifest) === Object.prototype &&
    Object.keys(manifest).length === keys.length &&
    keys.every(key => Object.hasOwn(manifest, key) && manifest[key] === pin[key]),
    code, "Manifest differs from the pinned release");
  return pin;
}

function descriptorText(data, offset) {
  let value = "";
  for (const byte of data.subarray(offset, offset + 32)) {
    if (!byte) break;
    if (byte < 32 || byte > 126) return "";
    value += String.fromCharCode(byte);
  }
  return value;
}

// Parity with scripts/picco_image.py. Only the new application has to occupy
// the entire input. The images inside a dump are followed by unused slot data.
async function espImage(data, layout, { bootloader = false, exact = false } = {}) {
  const check = (ok, reason) => requireValid(ok, exact ? "firmware_invalid" : "backup_invalid", reason);
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  check(data.length >= 24 && data[0] === 0xe9 && data[1] >= 1 && data[1] <= 16 &&
    view.getUint16(12, true) === layout.chip && data[23] <= 1, "Invalid ESP image header or chip");
  let cursor = 24, checksum = 0xef, version = "";
  for (let i = 0; i < data[1]; i++) {
    check(cursor + 8 <= data.length, "Missing segment header");
    const length = view.getUint32(cursor + 4, true);
    cursor += 8;
    check(length <= data.length - cursor, "Truncated segment");
    if (i === 0 && !bootloader) {
      check(length >= 256 && view.getUint32(cursor, true) === 0xabcd5432, "Missing app descriptor");
      version = descriptorText(data, cursor + 16);
      if (exact && layout.pin.project) {
        check(descriptorText(data, cursor + 48) === layout.pin.project, "Wrong ESP application project");
      }
    }
    const end = cursor + length;
    while (cursor < end) checksum ^= data[cursor++];
  }
  const checksumAt = Math.floor(cursor / 16) * 16 + 15;
  check(checksumAt < data.length && !data.subarray(cursor, checksumAt).some(Boolean) &&
    data[checksumAt] === checksum, "Bad ESP padding or checksum");
  const end = checksumAt + 1;
  if (data[23]) {
    check(end + 32 <= data.length &&
      equal(await digest(data.subarray(0, end)), data.subarray(end, end + 32)), "Bad ESP image SHA-256");
  }
  if (exact) {
    check(data[23] === 1 && end + 32 === data.length && version === layout.pin.version,
      "Missing digest, trailing data or wrong application version");
  }
  return version;
}

// ESP-IDF bootloader_common_ota_select_crc: zlib.crc32(seq_le, 0xffffffff).
// Accept only two committed records. Empty, transitional, rollback and tied
// selections are not safe for an in-place update. No OTA metadata is written.
function x4Slot(backup) {
  const data = new DataView(backup.buffer, backup.byteOffset, backup.byteLength);
  function sequence(offset) {
    const seq = data.getUint32(offset, true);
    const state = data.getUint32(offset + 24, true);
    let crc = seq;
    for (let i = 0; i < 32; i++) crc = (crc >>> 1) ^ ((crc & 1) ? 0xedb88320 : 0);
    requireValid(seq !== 0 && seq !== 0xffffffff && state === 2 &&
      data.getUint32(offset + 28, true) === (~crc >>> 0),
      "backup_invalid", "Unconfirmed X4 boot selection");
    return seq;
  }
  const a = sequence(0xe000), b = sequence(0xf000);
  requireValid(a !== b, "backup_invalid", "Ambiguous X4 boot selection");
  return (Math.max(a, b) - 1) % 2;
}

export async function validateBackup(backup, model = "picco") {
  const layout = profile(model);
  const { flashBytes, tableSHA256, appBytes } = layout;
  requireValid(bytesOfSize(backup, flashBytes), "backup_invalid", "Expected a full flash dump");
  requireValid(await sha256(backup.subarray(TABLE, TABLE + SECTOR)) === tableSHA256,
    "backup_invalid", "Unknown partition table");
  await espImage(backup.subarray(0, TABLE), layout, { bootloader: true });
  const slot = model === "x4" ? x4Slot(backup) : 0;
  const offset = layout.appOffsets[slot];
  if (model === "picco") await espImage(backup.subarray(0x20000, offset), layout);
  let version;
  for (const start of layout.appOffsets) {
    const installed = await espImage(backup.subarray(start, start + appBytes), layout);
    if (start === offset) version = installed;
  }
  return { version, bytes: flashBytes, offset, sha256: await sha256(backup) };
}

export async function validateRelease(image, manifest, model) {
  const pin = validateManifest(manifest, model);
  requireValid(bytesOfSize(image, pin.bytes), "firmware_invalid", "Wrong firmware length");
  const version = await espImage(image, profile(model), { exact: true });
  requireValid(await sha256(image) === pin.sha256, "firmware_invalid", "Firmware SHA-256 mismatch");
  return { version, bytes: pin.bytes, sha256: pin.sha256 };
}

export async function validateUpdate(backup, image, manifest, model) {
  const release = await validateRelease(image, manifest, model);
  const eraseBytes = Math.ceil(release.bytes / SECTOR) * SECTOR;
  const saved = await validateBackup(backup, model);
  const layout = profile(model);
  requireValid(layout.appOffsets.includes(saved.offset) && eraseBytes <= layout.appBytes &&
    saved.offset + layout.appBytes <= layout.flashBytes, "firmware_invalid", "Out of bounds application");
  return { ...release, offset: saved.offset, eraseBytes, backup: saved };
}

export async function validateReadback(backup, image, manifest, readback, model) {
  const { version, bytes, offset, eraseBytes } = await validateUpdate(backup, image, manifest, model);
  const end = offset + eraseBytes;
  requireValid(bytesOfSize(readback, backup.length) &&
    equal(readback.subarray(0, offset), backup.subarray(0, offset)) &&
    equal(readback.subarray(offset, offset + bytes), image) &&
    readback.subarray(offset + bytes, end).every(b => b === 0xff) &&
    equal(readback.subarray(end), backup.subarray(end)),
    "readback_mismatch", "Flash readback differs from the expected complete image");
  return { version, bytes: backup.length, sha256: await sha256(readback) };
}

// Bound the decoded stream too, including when the server omits Content-Length.
export async function readReleaseAsset(response, bytes) {
  requireValid(response.status === 200 && response.body, "firmware_fetch", "Release asset unavailable");
  const reader = response.body.getReader();
  const data = new Uint8Array(bytes);
  let cursor = 0;
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      requireValid(value.byteLength <= bytes - cursor, "firmware_invalid", "Release asset too large");
      data.set(value, cursor);
      cursor += value.byteLength;
    }
  } finally {
    await reader.cancel().catch(() => {});
    reader.releaseLock();
  }
  requireValid(cursor === bytes, "firmware_invalid", "Truncated release asset");
  return data;
}

// A byte-for-byte match also rejects duplicate JSON keys and extra fields.
export function parseManifest(raw, model) {
  const expected = canonical(profile(model).pin);
  requireValid(bytesOfSize(raw, expected.length) && equal(raw, expected),
    "firmware_invalid", "Unexpected release manifest");
  return validateManifest(JSON.parse(new TextDecoder().decode(raw)), model);
}

export async function loadFirmware({ signal, model } = {}) {
  const pin = profile(model).pin;
  validateManifest(pin, model);
  async function asset(name, bytes) {
    try {
      const response = await fetch(new URL(name, import.meta.url), {
        signal, cache: "no-store", mode: "same-origin", credentials: "omit", redirect: "error",
      });
      return await readReleaseAsset(response, bytes);
    } catch (error) {
      signal?.throwIfAborted();
      if (error.code === "firmware_invalid") throw error;
      throw Object.assign(new Error("Cannot fetch the local release"), { code: "firmware_fetch" });
    }
  }
  const manifestName = pin.image.replace(/\.bin$/, ".json");
  const manifest = parseManifest(await asset(manifestName, canonical(pin).length), model);
  const image = await asset(pin.image, pin.bytes);
  await validateRelease(image, manifest, model);
  signal?.throwIfAborted();
  return { image, manifest };
}

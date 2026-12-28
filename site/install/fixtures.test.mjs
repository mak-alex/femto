// Synthetic flash images shared by the release and serial transport tests.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { APP_OFFSET, FLASH_BYTES } from "./verify.mjs";

const hash = (data, algorithm = "sha256") => createHash(algorithm).update(data).digest();
const table = 0x8000;
const recovery = 0x20000;

export function image(version, chip = 9) {
  const data = Buffer.alloc(336);
  data[0] = 0xe9;
  data[1] = data[23] = 1;
  data.writeUInt16LE(chip, 12);
  data.writeUInt32LE(0x3c000020, 24);
  data.writeUInt32LE(256, 28);
  data.writeUInt32LE(0xabcd5432, 32);
  data.write(version, 48);
  data[303] = data.subarray(32, 288).reduce((a, b) => a ^ b, 0xef);
  hash(data.subarray(0, 304)).copy(data, 304);
  return data;
}

// Rebuild the reference table independently, including the legacy ESP-IDF
// checksum for these exact records. A modified table never matches the pin.
export function partitionTable(model = "picco") {
  const rows = model === "x4" ? [
    "nvs,data,nvs,0x9000,0x5000,",
    "otadata,data,ota,0xe000,0x2000,",
    "app0,app,ota_0,0x10000,0x640000,",
    "app1,app,ota_1,0x650000,0x640000,",
    "spiffs,data,spiffs,0xc90000,0x360000,",
    "coredump,data,coredump,0xff0000,0x10000,",
  ] : readFileSync(new URL("../../firmware/picco/partitions.csv", import.meta.url), "utf8")
    .split("\n").filter(line => line.trim() && !line.startsWith("#"));
  const subtypes = { nvs: 2, ota: 0, factory: 0, ota_0: 16, ota_1: 17, spiffs: 0x82, coredump: 3 };
  const result = Buffer.alloc(4096, 0xff);
  let cursor = 0;
  for (const row of rows) {
    const [name, type, subtype, offset, size, flags] = row.split(",").map(v => v.trim());
    assert.equal(flags, "");
    result.fill(0, cursor, cursor + 32);
    result.writeUInt16LE(0x50aa, cursor);
    result[cursor + 2] = type === "app" ? 0 : 1;
    result[cursor + 3] = subtypes[subtype];
    result.writeUInt32LE(Number(offset), cursor + 4);
    result.writeUInt32LE(Number(size), cursor + 8);
    result.write(name, cursor + 12);
    cursor += 32;
  }
  assert.equal(cursor, 192);
  result.writeUInt16LE(0xebeb, cursor);
  hash(result.subarray(0, cursor), "md5").copy(result, cursor + 16);
  return result;
}

export function backup(model = "picco") {
  assert.ok(["picco", "x4"].includes(model));
  const data = Buffer.alloc(FLASH_BYTES, 0xff);
  partitionTable(model).copy(data, table);
  if (model === "picco") {
    image("loader").copy(data);
    image("recovery").copy(data, recovery);
    image("existing-app").copy(data, APP_OFFSET);
  } else {
    image("loader", 5).copy(data);
    image("active", 5).copy(data, 0x10000);
    image("alternate", 5).copy(data, 0x650000);
    // Known independent zlib CRC32 vectors with seed 0xffffffff.
    for (const [offset, seq, crc] of [[0xe000, 3, 0xed4a5011], [0xf000, 2, 0x55f63774]]) {
      data.writeUInt32LE(seq, offset);
      data.writeUInt32LE(2, offset + 24);
      data.writeUInt32LE(crc, offset + 28);
    }
  }
  data[FLASH_BYTES - 1] = 0xa5;
  return data;
}

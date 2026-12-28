// A synthetic Web Serial peer runs the real bundled ESPLoader, down to the
// SLIP frames. No access to a device, user's data, or network.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { PiccoFlasher } from "./flash.mjs";
import { backup } from "./fixtures.test.mjs";
import { APP_OFFSET, FLASH_BYTES, PIN, profile } from "./verify.mjs";

const usb = { usbVendorId: 0x303a, usbProductId: 0x1001 };
const staged = new URL("../../_site/install/" + PIN.image, import.meta.url);
const skip = !process.env.FOLIOINK_TEST_SITE_RELEASE && !existsSync(staged) &&
  "Stage the pinned firmware with scripts/prepare-site-release.mjs first";

function escape(frame) {
  const data = Buffer.alloc(2 + frame.length * 2);
  let n = 0;
  data[n++] = 0xc0;
  for (const byte of frame) {
    if (byte === 0xc0 || byte === 0xdb) {
      data[n++] = 0xdb;
      data[n++] = byte === 0xc0 ? 0xdc : 0xdd;
    } else {
      data[n++] = byte;
    }
  }
  data[n++] = 0xc0;
  return data.subarray(0, n);
}

function unescape(bytes) {
  assert.equal(bytes[0], 0xc0);
  assert.equal(bytes.at(-1), 0xc0);
  const data = Buffer.alloc(bytes.length);
  let n = 0;
  for (let i = 1; i < bytes.length - 1; i++) {
    data[n++] = bytes[i] === 0xdb ? (bytes[++i] === 0xdc ? 0xc0 : 0xdb) : bytes[i];
  }
  return data.subarray(0, n);
}

class SerialPeer extends EventTarget {
  info = { ...usb };
  signals = [];
  registers = [];
  commands = [];
  reads = [];
  attempts = 0;
  blocks = 0;
  chipId = 9;
  flags = 0x600;
  encryption = 0;
  id = 0x1840ef;
  efuses = new Map();
  getInfo() { return this.info; }
  async requestPort(options) {
    assert.deepEqual(options, { filters: [usb] });
    return this;
  }
  async open(options) {
    assert.equal(options.baudRate, 115200);
    this.readable = new ReadableStream({ start: controller => { this.output = controller; } });
    this.writable = new WritableStream({ write: frame => this.receive(unescape(frame)) });
  }
  async close() {
    assert.ok(!this.readable.locked && !this.writable.locked);
    this.readable = this.writable = null;
    this.closed = true;
  }
  async setSignals(lines) { this.signals.push(lines); }

  receive(frame) {
    const send = bytes => this.output.enqueue(escape(bytes));
    if (frame.length === 4) {
      // Number of bytes acknowledged since the start of the current read.
      const done = frame.readUInt32LE();
      assert.equal(done, this.ack += 4096);
      if (done < this.chunk.length) return send(this.chunk.subarray(done, done + 4096));
      const digest = createHash("md5").update(this.chunk).digest();
      if (this.badDigest) digest[0] ^= 1;
      return send(digest);
    }
    const op = frame[1], body = frame.subarray(8);
    assert.equal(frame[0], 0);
    assert.equal(frame.readUInt16LE(2), body.length);
    this.commands.push(op);
    const value = (index = 0) => body.readUInt32LE(index * 4);
    const ack = (number = 0, data = Buffer.alloc(0), fail = false) => {
      const result = Buffer.alloc(10 + data.length);
      result[0] = 1;
      result[1] = op;
      result.writeUInt16LE(data.length + 2, 2);
      result.writeUInt32LE(number, 4);
      result.set(data, 8);
      result[8 + data.length] = fail ? 1 : 0;
      send(result);
    };
    switch (op) {
      case 0x08: // SYNC, ROM responds eight times
        for (let i = 0; i < 8; i++) ack(0x20120707);
        break;
      case 0x14: {
        const info = Buffer.alloc(20);
        info.writeUInt32LE(this.flags);
        info[4] = this.encryption;
        info.writeUInt32LE(this.chipId, 12);
        ack(0, info);
        break;
      }
      case 0x0a: // READ_REG, including SPI_RDID result
        // READ_REG can return plausible data with a failure status.
        ack(value() === 0x60002058 ? this.id : this.efuses.get(value()) ?? 0,
          Buffer.alloc(0), value() === this.failedRegister);
        break;
      case 0x09:
        this.registers.push([value(), value(1)]);
        ack();
        break;
      case 0x05: case 0x07: ack(); break; // RAM stub
      case 0x06: ack(); send(Buffer.from("OHAI")); break;
      case 0xd2: { // READ_FLASH
        const offset = value(), size = value(1);
        assert.equal(value(2), 4096);
        assert.ok(value(3) >= 1);
        this.reads.push([offset, size]);
        this.onRead?.(offset, size);
        this.chunk = this.storage.subarray(offset, offset + size);
        this.ack = 0;
        ack();
        send(this.chunk.subarray(0, this.shortFrame ? 4095 : 4096));
        break;
      }
      case 0x02: // FLASH_BEGIN
        this.attempts++;
        this.write = { length: value(), blocks: value(1), size: value(2), address: value(3) };
        ack();
        break;
      case 0x03: // FLASH_DATA
        assert.equal(value(1), this.blocks++);
        assert.equal(value(), 4096);
        assert.equal(body.length, 4096 + 16);
        this.storage.set(body.subarray(16), this.write.address + 4096 * value(1));
        ack(0, Buffer.alloc(0), this.failWrite);
        break;
      case 0x04:
        assert.equal(value(), 1); // remain in stub for full readback
        if (this.corruptReadback) this.storage[0x15000] ^= 1;
        ack();
        break;
      default: assert.fail("Unexpected command " + op.toString(16));
    }
  }
}

test("port must be explicitly chosen and expose native Espressif USB JTAG IDs", async () => {
  const serial = new SerialPeer();
  assert.throws(() => new PiccoFlasher({ model: "unknown" }), { code: "chip" });
  await assert.rejects(new PiccoFlasher({ serial: null }).connect(), { code: "unsupported" });
  for (const info of [{}, { ...usb, usbVendorId: 0x1234 }, { ...usb, usbProductId: 9 }]) {
    serial.info = info;
    await assert.rejects(new PiccoFlasher({ serial }).connect(), { code: "port" });
    assert.equal(serial.readable, undefined);
  }
  serial.requestPort = async () => { throw new DOMException("private-port-name", "NotFoundError"); };
  await assert.rejects(new PiccoFlasher({ serial }).connect(), { code: "cancelled", message: "cancelled" });
});

test("block chip mismatch, security flags and encryption before uploading a stub", async () => {
  for (const [state, code] of [
    [{ chipId: 5 }, "chip"], [{ flags: 1 }, "security"], [{ flags: 4 }, "security"],
    [{ flags: 0x800 }, "security"], [{ encryption: 3 }, "security"],
    [{ efuses: new Map([[0x60007034, 1 << 18]]) }, "security"],
    [{ efuses: new Map([[0x60007038, 1 << 20]]) }, "security"],
    [{ id: 0x1740ef }, "flash-size"], [{ id: 0x1840ff }, "flash-size"],
  ]) {
    const serial = Object.assign(new SerialPeer(), state);
    const device = new PiccoFlasher({ serial });
    await assert.rejects(device.connect(), { code });
    await device.close();
    if (code !== "flash-size") assert.ok(!serial.commands.includes(5));
    assert.equal(serial.attempts, 0);
    assert.ok(serial.closed);
  }
});

test("bad frame or corrupt transfer checksum fails closed", async () => {
  for (const kind of ["badDigest", "shortFrame"]) {
    const serial = new SerialPeer();
    serial[kind] = true;
    serial.storage = Buffer.alloc(256 * 1024, 0xdb);
    const device = new PiccoFlasher({ serial });
    assert.deepEqual(await device.connect(), { chip: "esp32s3", flashBytes: FLASH_BYTES });
    await assert.rejects(device.backup(), { code: "read" });
    assert.throws(() => device.backupFile(), { code: "state" });
    await device.close();
    assert.equal(serial.attempts, 0);
    assert.ok(serial.closed);
  }
});

// Independent ESP32-C3 eFuse register layout. Bit 23 of the high
// word is the top bit of the four-bit minor version, not the major.
function c3Version(serial, major, minor) {
  serial.efuses.set(0x60008850, (minor & 7) << 18);
  serial.efuses.set(0x60008858, (major << 24) | ((minor >> 3) << 23));
}

test("X4 reads a supported full C3 revision from ROM before uploading any stub", async () => {
  for (const [major, minor, failedRegister] of [
    [0, 0], [0, 1], [0, 2], [0, 5], [0, 12], [1, 0], [1, 4], [2, 4], [3, 15],
    [0, 4, 0x60008850], [0, 4, 0x60008858],
  ]) {
    const serial = new SerialPeer();
    serial.chipId = 5;
    c3Version(serial, major, minor);
    serial.failedRegister = failedRegister;
    const device = new PiccoFlasher({ model: "x4", serial });
    await assert.rejects(device.connect(), { code: "chip" });
    await device.close();
    assert.ok(!serial.commands.includes(5));
    assert.equal(serial.registers.length, 0);
    assert.equal(serial.attempts, 0);
  }
  for (const [major, minor] of [[0, 3], [0, 4], [1, 1]]) {
    const serial = new SerialPeer();
    serial.chipId = 5;
    c3Version(serial, major, minor);
    const device = new PiccoFlasher({ model: "x4", serial });
    assert.deepEqual(await device.connect(), { chip: "esp32c3", flashBytes: FLASH_BYTES });
    await device.close();
  }
});

function session(model = "picco", onProgress) {
  const serial = new SerialPeer();
  serial.chipId = model === "picco" ? 9 : 5;
  if (model === "x4") c3Version(serial, 0, 4);
  serial.storage = backup(model);
  const device = new PiccoFlasher({ model, serial, onProgress });
  return { serial, device };
}

async function ready(model = "picco") {
  const reader = session(model);
  await reader.device.connect();
  await reader.device.backup();
  reader.device.backupFile();
  reader.device.confirmBackupSaved();
  return reader;
}

function firmware(model = "picco") {
  const manifest = profile(model).pin;
  const image = readFileSync(new URL("../../_site/install/" + manifest.image, import.meta.url));
  return { image, manifest, confirmed: true };
}

test("actual serial traffic: two backups, a single bounded Picco app, full verification, watchdog reset", { skip }, async () => {
  const phases = new Set();
  const { serial, device } = session("picco", ({ phase }) => phases.add(phase));
  const original = Buffer.from(serial.storage);
  await device.connect();
  assert.ok(serial.signals.some(v => v.dataTerminalReady));
  assert.ok(serial.signals.some(v => v.requestToSend));
  await assert.rejects(device.install(), { code: "state" });
  const saved = await device.backup();
  assert.equal(saved.sha256, createHash("sha256").update(original).digest("hex"));
  assert.throws(() => device.confirmBackupSaved(), { code: "state" });
  const { blob, filename } = device.backupFile();
  assert.match(filename, /^folioink-picco-backup-[0-9a-f]{16}\.bin$/);
  assert.equal(blob.size, FLASH_BYTES);
  assert.ok(original.equals(new Uint8Array(await blob.arrayBuffer())));
  await assert.rejects(device.install(), { code: "state" });
  device.confirmBackupSaved();
  await assert.rejects(device.install(), { code: "confirmation" });
  assert.equal(serial.attempts, 0);
  const request = firmware();
  const operation = device.install(request);
  request.image.fill(0); // caller cannot mutate the bytes after validation
  await assert.rejects(device.abort(), { code: "busy" });
  await assert.rejects(device.install(request), { code: "state" });
  assert.deepEqual(await operation, { version: PIN.version });
  await assert.rejects(device.install(request), { code: "state" });
  const blocks = Math.ceil(PIN.bytes / 4096);
  assert.equal(serial.attempts, 1);
  assert.deepEqual(serial.write, { length: PIN.bytes, address: APP_OFFSET, blocks, size: 4096 });
  assert.equal(serial.blocks, blocks);
  assert.ok(!serial.commands.some(op => [0xd0, 0xd1].includes(op)));
  assert.deepEqual(serial.registers.slice(-4), [
    [0x600080b0, 0x50d83aa1], [0x6000809c, 2000], [0x60008098, 0xd0000102], [0x600080b0, 0],
  ]);
  assert.deepEqual([...phases], ["connect", "backup", "backup-verify", "validate", "write", "verify", "reset"]);
  assert.equal(serial.reads.reduce((n, [, size]) => n + size, 0), 3 * FLASH_BYTES + 0x20000);
  const expected = firmware().image;
  expected.copy(original, APP_OFFSET);
  original.fill(0xff, APP_OFFSET + expected.length, APP_OFFSET + blocks * 4096);
  assert.ok(original.equals(serial.storage));
  await device.close();
  assert.ok(serial.closed);
});

test("cancellation drains one window and leaves no path to install", async () => {
  let closing;
  const { serial, device } = session("picco", ({ phase, done }) => {
    if (phase === "backup" && done) closing = device.abort();
  });
  await device.connect();
  await assert.rejects(device.backup(), { code: "cancelled" });
  await closing;
  assert.equal(serial.reads.length, 1);
  await assert.rejects(device.install(), { code: "state" });
  assert.ok(serial.closed);
  assert.equal(serial.attempts, 0);
});

test("two valid but different reads cannot be exported or confirmed", async () => {
  const { serial, device } = session();
  let pass = 0;
  serial.onRead = offset => {
    if (!offset && ++pass === 2) serial.storage[FLASH_BYTES - 1] ^= 1;
  };
  await device.connect();
  await assert.rejects(device.backup(), { code: "backup-mismatch" });
  assert.throws(() => device.backupFile(), { code: "state" });
  await device.close();
  assert.equal(serial.attempts, 0);
});

test("hardware, security, current active slot and release must still match after confirmation", { skip }, async () => {
  for (const failure of ["disconnected", "security", "flash-size", "backup-mismatch", "firmware_invalid"]) {
    const { serial, device } = await ready();
    const request = firmware();
    if (failure === "disconnected") serial.dispatchEvent(new Event("disconnect"));
    if (failure === "security") serial.efuses.set(0x60007034, 1 << 18);
    if (failure === "flash-size") serial.id = 0x1840c8;
    if (failure === "backup-mismatch") serial.storage[0x15000] ^= 1;
    if (failure === "firmware_invalid") request.image[100] ^= 1;
    await assert.rejects(device.install(request), { code: failure });
    await device.close();
    assert.equal(serial.attempts, 0);
  }
});

test("failed write or readback must never retry or boot the unverified app", { skip }, async () => {
  for (const failure of ["write", "readback_mismatch"]) {
    const { serial, device } = await ready();
    serial.failWrite = failure === "write";
    serial.corruptReadback = failure === "readback_mismatch";
    await assert.rejects(device.install(firmware()), { code: failure });
    await assert.rejects(device.install(firmware()), { code: "state" });
    assert.equal(device.backupFile().blob.size, FLASH_BYTES);
    await device.close();
    assert.equal(serial.attempts, 1);
    if (serial.failWrite) assert.equal(serial.blocks, 1);
    assert.ok(!serial.registers.some(([, value]) => value === 0xd0000102));
  }
});

const skipX4 = !process.env.FOLIOINK_TEST_SITE_RELEASE &&
  !existsSync(new URL("../../_site/install/folioink-x4.bin", import.meta.url)) && "Stage the X4 preview first";

test("X4 refuses a changed or unreadable revision even after backup confirmation", { skip: skipX4 }, async () => {
  for (const mutate of [
    serial => c3Version(serial, 0, 2),
    serial => c3Version(serial, 0, 3), // valid, but different from the connected chip
    serial => { serial.failedRegister = 0x60008850; },
  ]) {
    const { serial, device } = await ready("x4");
    mutate(serial);
    await assert.rejects(device.install(firmware("x4")), { code: "chip" });
    assert.equal(serial.attempts, 0);
    assert.equal(serial.blocks, 0);
    await device.close();
  }
});

test("X4 C3 uses the confirmed active slot, preserving OTA records and the other app", { skip: skipX4 }, async () => {
  for (const address of [0x10000, 0x650000]) {
    const { serial, device } = session("x4");
    if (address === 0x650000) {
      serial.storage.writeUInt32LE(4, 0xf000);
      serial.storage.writeUInt32LE(0x709d68a8, 0xf000 + 28);
    }
    const before = Buffer.from(serial.storage);
    assert.deepEqual(await device.connect(), { chip: "esp32c3", flashBytes: FLASH_BYTES });
    assert.equal((await device.backup()).offset, address);
    device.backupFile();
    device.confirmBackupSaved();
    const request = firmware("x4");
    await device.install(request);
    await device.close();
    assert.equal(serial.attempts, 1);
    assert.equal(serial.write.address, address);
    assert.equal(serial.write.size, 4096);
    const end = address + Math.ceil(request.image.length / 4096) * 4096;
    assert.ok(serial.storage.subarray(0, address).equals(before.subarray(0, address)));
    assert.ok(serial.storage.subarray(end).equals(before.subarray(end)));
    assert.deepEqual(serial.registers.slice(-4), [
      [0x600080a8, 0x50d83aa1], [0x60008094, 2000], [0x60008090, 0xd0000102], [0x600080a8, 0],
    ]);
  }
  const { serial, device } = await ready("x4");
  serial.storage[0xe000] ^= 1;
  await assert.rejects(device.install(firmware("x4")), { code: "backup-mismatch" });
  await device.close();
  assert.equal(serial.attempts, 0);
});

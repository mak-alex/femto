// One user-selected USB Serial/JTAG port, one validated backup, one app write.
// The vendor bundle contains both RAM stubs. This module never fetches anything.
import { ESPLoader, Transport, md5 } from "./vendor/esp.mjs";
import { profile, validateBackup, validateUpdate, validateReadback } from "./verify.mjs";

const USB = Object.freeze({ usbVendorId: 0x303a, usbProductId: 0x1001 });
const SECTOR = 4096;
const WINDOW = 64 * SECTOR;
const PREFLIGHT_BYTES = 0x20000; // Includes both boards’ partition tables and OTA selection records.

// ESP32-S3 and C3 TRMs, RTC_CNTL and eFuse register maps. Offsets relative
// to RTC_CNTL_BASE follow Espressif esptool 5.7.0 targets/esp32{s3,c3}.py.
const CHIPS = {
  picco: { name: "ESP32-S3", id: 9, efuse: 0x60007000, wdt: 0x98 },
  x4:    { name: "ESP32-C3", id: 5, efuse: 0x60008800, wdt: 0x90 },
};
const RTC = 0x60008000;
const WDT_KEY = 0x50d83aa1;
const SWD_KEY = 0x8f1d312a;
const silent = { clean() {}, writeLine() {}, write() {} };

class FlashError extends Error {
  constructor(code) {
    super(code);
    this.code = code;
  }
}

function check(ok, code) {
  if (!ok) throw new FlashError(code);
}

function same(a, b) {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

function words(...values) {
  const data = new Uint8Array(4 * values.length);
  const view = new DataView(data.buffer);
  values.forEach((n, i) => view.setUint32(4 * i, n, true));
  return data;
}

// Keep the official transport for ROM commands and USB signalling. For bulk
// data use a bounded SLIP decoder instead of appending arrays byte by byte.
class USBTransport extends Transport {
  trace() {} // Including any data received from a device on a failed sync.

  async write(data) {
    const writer = this.device.writable.getWriter();
    try {
      await writer.write(this.slipWriter(data));
    } finally {
      writer.releaseLock();
    }
  }

  async packet(size) {
    const result = new Uint8Array(size);
    let count = -1, escape = false;
    const deadline = Date.now() + 10000;
    while (Date.now() < deadline) {
      if (!this.buffer.length) {
        check(this.device.readable, "disconnected");
        await new Promise(resolve => setTimeout(resolve, 1));
        continue;
      }
      const input = this.buffer;
      this.flushInput();
      for (let i = 0; i < input.length; i++) {
        let byte = input[i];
        if (count < 0) {
          check(byte === 0xc0, "read");
          count = 0;
          continue;
        }
        if (escape) {
          check(byte === 0xdc || byte === 0xdd, "read");
          byte = byte === 0xdc ? 0xc0 : 0xdb;
          escape = false;
        } else if (byte === 0xdb) {
          escape = true;
          continue;
        } else if (byte === 0xc0) {
          check(count === size, "read");
          this.buffer = input.subarray(i + 1);
          return result;
        }
        check(count < size, "read");
        result[count++] = byte;
      }
    }
    throw new FlashError("read");
  }
}

// READ_FLASH ends with a separate checksum frame. esptool-js 0.7.1's
// readFlash stops at the last data packet. Consume and verify the trailer
// here, with the same ACK protocol as esptool.py. MD5 is only the stub's
// transfer checksum. The pinned release and backup use SHA-256.
async function readWindow(loader, offset, output) {
  const status = await loader.checkCommand("read flash", loader.ESP_READ_FLASH,
    words(offset, output.length, SECTOR, 16));
  check(status === 0, "read");
  for (let n = 0; n < output.length; n += SECTOR) {
    output.set(await loader.transport.packet(SECTOR), n);
    await loader.transport.write(words(n + SECTOR));
  }
  check(same(await loader.transport.packet(16), md5(output)), "read");
}

async function register(loader, address) {
  // checkCommand also checks the status bytes for a failed register read.
  return await loader.checkCommand("read register", loader.ESP_READ_REG, words(address));
}

// Espressif ESP32-C3 chip errata, "Chip Revision Identification". The
// preview drops v0.0–v0.2. Unknown revisions require review even if the
// ESP image header has room for them. Never infer a panel from this value.
async function x4Revision(loader) {
  // esptool-js 0.7.1 getChipRevision() returns only three low minor bits.
  // Use its full eFuse decoders with status-checked READ_REG commands.
  const reader = { readReg: address => register(loader, address) };
  const major = await loader.chip.getMajorChipVersion(reader);
  const minor = await loader.chip.getMinorChipVersion(reader);
  check(Number.isInteger(major) && Number.isInteger(minor) &&
    ((major === 0 && (minor === 3 || minor === 4)) || (major === 1 && minor === 1)), "chip");
  return major * 100 + minor;
}

async function checkProtection(loader, chip) {
  const crypt = await register(loader, chip.efuse + 0x34);
  const boot = await register(loader, chip.efuse + 0x38);
  check((crypt & (7 << 18)) === 0 && (boot & (1 << 20)) === 0, "security");
}

async function checkROM(loader, chip) {
  check(loader.chip.CHIP_NAME === chip.name && loader.chip.IMAGE_CHIP_ID === chip.id, "chip");
  check(!loader.syncStubDetected && !loader.IS_STUB && !loader.secureDownloadMode, "security");
  const info = await loader.getSecurityInfo(false);
  // Only the download cache-disable flags are benign here. Reject unknown
  // flags, locked devices, Secure Boot, Secure Download and any encryption.
  check(info.chipId === chip.id && info.flashCryptCnt === 0 &&
    Number.isInteger(info.flags) && (info.flags & ~0x600) === 0, "security");
  await checkProtection(loader, chip);
}

// USB Serial/JTAG can keep the previous application's RTC watchdog active
// across reset. As in esptool, stop it and enable SWD autofeed for the stub.
// All writes here are to volatile RTC registers. Never program an eFuse.
async function prepareWatchdogs(loader, chip) {
  const base = RTC + chip.wdt;
  await loader.writeReg(base + 0x18, WDT_KEY);
  try {
    await loader.writeReg(base, 0);
  } finally {
    await loader.writeReg(base + 0x18, 0);
  }
  const swd = await register(loader, base + 0x1c);
  await loader.writeReg(base + 0x20, SWD_KEY);
  try {
    await loader.writeReg(base + 0x1c, swd | 0x80000000);
  } finally {
    await loader.writeReg(base + 0x20, 0);
  }
}

// RTS alone can strand a USB-JTAG Picco in the ROM. Use the RTC watchdog
// reset sequence for the detected S3 or C3. Never reset an unverified write.
async function reboot(loader, chip) {
  const base = RTC + chip.wdt;
  await loader.writeReg(base + 0x18, WDT_KEY);
  try {
    await loader.writeReg(base + 4, 2000);
    await loader.writeReg(base, 0xd0000102);
  } finally {
    await loader.writeReg(base + 0x18, 0);
  }
}

function checkPort(port) {
  const info = port.getInfo();
  check(info.usbVendorId === USB.usbVendorId && info.usbProductId === USB.usbProductId, "port");
}

async function flashId(loader, layout) {
  check(loader.IS_STUB, "connect");
  const id = (await loader.readFlashId()) & 0xffffff;
  const size = loader.DETECTED_FLASH_SIZES[id >>> 16];
  check((id & 255) !== 0 && (id & 255) !== 255 && size &&
    loader.flashSizeBytes(size) === layout.flashBytes, "flash-size");
  return id;
}

export class PiccoFlasher {
  #model;
  #chip;
  #layout;
  #serial;
  #notify;
  #port;
  #loader;
  #id;
  #revision;
  #backup;
  #info;
  #state = "new";
  #lost = false;
  #cancel = false;
  #resetOnClose = false;
  #pending;
  #closing;

  constructor({ model = "picco", onProgress = () => {}, serial = globalThis.navigator?.serial } = {}) {
    check(Object.hasOwn(CHIPS, model), "chip");
    this.#model = model;
    this.#layout = profile(model);
    this.#chip = CHIPS[model];
    this.#serial = serial;
    this.#notify = onProgress;
  }

  #disconnect = () => { this.#lost = true; };

  #active() {
    check(!this.#lost, "disconnected");
    check(!this.#cancel, "cancelled");
  }

  #progress(phase, done = 0, total = 1) {
    // UI errors must never interrupt a flash operation.
    try { this.#notify({ phase, done, total }); } catch {}
  }

  async #step(code, action) {
    this.#active();
    try {
      const result = await action();
      if (code !== "reset") this.#active();
      return result;
    } catch (error) {
      if (code !== "reset") this.#active();
      if (code === "verify" && error.code === "read") throw new FlashError("verify");
      if (error instanceof FlashError) throw error;
      throw new FlashError(code);
    }
  }

  #run(state, action) {
    check(!this.#pending && !this.#closing, "busy");
    this.#state = state;
    // Set the lock before notifying UI, but call requestPort in the original
    // click task so user activation is preserved.
    this.#pending = Promise.resolve().then(action).catch(error => {
      this.#state = "failed";
      throw error;
    }).finally(() => { this.#pending = undefined; });
    return this.#pending;
  }

  async connect() {
    check(this.#state === "new", "state");
    check(globalThis.isSecureContext !== false && this.#serial?.requestPort &&
      globalThis.crypto?.subtle, "unsupported");
    return this.#run("connecting", async () => {
      this.#progress("connect");
      const port = await this.#step("port", async () => {
        try {
          return await this.#serial.requestPort({ filters: [USB] });
        } catch (error) {
          if (error.name === "NotFoundError") throw new FlashError("cancelled");
          throw error;
        }
      });
      checkPort(port);
      this.#port = port;
      port.addEventListener("disconnect", this.#disconnect);
      const transport = new USBTransport(port);
      transport.setDeviceLostCallback(this.#disconnect);
      const loader = this.#loader = new ESPLoader({
        transport, baudrate: 115200, serialOptions: { bufferSize: 256 * 1024 },
        terminal: silent, enableTracing: false, debugLogging: false,
      });
      await this.#step("connect", () => loader.detectChip("usb_reset", 2));
      await this.#step("security", () => checkROM(loader, this.#chip));
      if (this.#model === "x4") this.#revision = await this.#step("chip", () => x4Revision(loader));
      await this.#step("connect", async () => {
        await prepareWatchdogs(loader, this.#chip);
        await loader.runStub();
        this.#resetOnClose = loader.IS_STUB;
      });
      this.#id = await this.#step("flash-size", () => flashId(loader, this.#layout));
      this.#state = "connected";
      this.#progress("connect", 1);
      return { chip: this.#layout.pin.chip, flashBytes: this.#layout.flashBytes };
    });
  }

  async #dump(phase) {
    const output = new Uint8Array(this.#layout.flashBytes);
    this.#progress(phase, 0, output.length);
    for (let offset = 0; offset < output.length; offset += WINDOW) {
      this.#active();
      const block = output.subarray(offset, offset + WINDOW);
      await readWindow(this.#loader, offset, block);
      this.#progress(phase, offset + block.length, output.length);
    }
    return output;
  }

  async backup() {
    check(this.#state === "connected", "state");
    return this.#run("reading", async () => {
      const copy = await this.#step("read", () => this.#dump("backup"));
      const second = await this.#step("read", () => this.#dump("backup-verify"));
      check(same(copy, second), "backup-mismatch");
      this.#info = Object.freeze(await validateBackup(copy, this.#model));
      this.#active();
      this.#backup = copy;
      this.#state = "backed-up";
      return this.#info;
    });
  }

  backupFile() {
    check(this.#backup && !this.#closing, "state");
    const blob = new Blob([this.#backup], { type: "application/octet-stream" });
    if (this.#state === "backed-up") this.#state = "exported";
    return { blob, filename: `folioink-${this.#model}-backup-${this.#info.sha256.slice(0, 16)}.bin` };
  }

  confirmBackupSaved() {
    check(this.#state === "exported" || this.#state === "saved", "state");
    this.#active();
    this.#state = "saved";
  }

  async install({ image, manifest, confirmed } = {}) {
    check(this.#state === "saved", "state");
    check(confirmed === true, "confirmation");
    this.#active();
    // Snapshot before the first await. Never write the caller's mutable buffer.
    check(image instanceof Uint8Array && image.length === this.#layout.pin.bytes, "firmware_invalid");
    const bytes = new Uint8Array(image);
    const metadata = { ...manifest };
    return this.#run("installing", async () => {
      this.#progress("validate");
      const plan = await validateUpdate(this.#backup, bytes, metadata, this.#model);
      const { appOffsets, appBytes } = this.#layout;
      const appOffset = plan.offset;
      check(appOffsets.includes(appOffset) && appOffset % SECTOR === 0 &&
        plan.bytes === bytes.length && plan.eraseBytes === Math.ceil(bytes.length / SECTOR) * SECTOR &&
        plan.eraseBytes <= appBytes && appOffset + appBytes <= this.#layout.flashBytes, "firmware_invalid");
      const loader = this.#loader;
      checkPort(this.#port);
      await this.#step("security", () => checkProtection(loader, this.#chip));
      const id = await this.#step("flash-size", () => flashId(loader, this.#layout));
      check(this.#id === id, "flash-size");
      const prefix = new Uint8Array(PREFLIGHT_BYTES);
      await this.#step("read", () => readWindow(loader, 0, prefix));
      check(same(prefix, this.#backup.subarray(0, prefix.length)), "backup-mismatch");
      if (this.#model === "x4") {
        const revision = await this.#step("chip", () => x4Revision(loader));
        // esp_image_header_t.min_chip_rev_full / max_chip_rev_full. Read
        // bounds from the same SHA-256-verified snapshot we are about to write.
        const header = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
        check(revision === this.#revision && revision >= header.getUint16(15, true) &&
          revision <= header.getUint16(17, true), "chip");
      }
      this.#progress("validate", 1);
      this.#active();
      this.#resetOnClose = false;
      // esptool-js pads the last uncompressed packet to FLASH_WRITE_SIZE.
      // Limit this to one erase sector, with no retries on uncertain ACKs.
      loader.FLASH_WRITE_SIZE = SECTOR;
      loader.WRITE_BLOCK_ATTEMPTS = 1;
      this.#progress("write", 0, bytes.length);
      await this.#step("write", () => loader.writeFlash({
        fileArray: [{ data: bytes, address: appOffset }],
        eraseAll: false, compress: false, flashMode: "keep", flashFreq: "keep", flashSize: "keep",
        reportProgress: (_index, done, total) => {
          this.#active();
          this.#progress("write", done, total);
        },
      }));
      const readback = await this.#step("verify", () => this.#dump("verify"));
      await validateReadback(this.#backup, bytes, metadata, readback, this.#model);
      this.#progress("reset");
      await this.#step("reset", () => reboot(loader, this.#chip));
      this.#state = "done";
      this.#progress("reset", 1);
      return { version: plan.version };
    });
  }

  async close() {
    check(this.#state !== "installing", "busy");
    if (this.#closing) return this.#closing;
    this.#cancel = true;
    this.#closing = this.#release();
    return this.#closing;
  }

  abort() { return this.close(); }

  async #release() {
    // Allow an in-flight bounded read to drain and acknowledge its checksum.
    await this.#pending?.catch(() => {});
    const port = this.#port, loader = this.#loader;
    this.#state = "closed";
    this.#backup = this.#loader = this.#port = undefined;
    if (!port) return;
    port.removeEventListener("disconnect", this.#disconnect);
    try {
      if (this.#resetOnClose && !this.#lost) await reboot(loader, this.#chip);
    } catch {
      throw new FlashError("reset");
    } finally {
      if (port.readable || port.writable) {
        await loader.transport.disconnect().catch(() => {});
      }
    }
  }
}

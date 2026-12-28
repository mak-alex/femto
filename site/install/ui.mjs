// One USB session belongs to exactly one model and one verified image.
const get = id => document.getElementById("usb-" + id);
const page = document.querySelector(".usb-wrap");
const targets = JSON.parse(page.dataset.targets);
const text = JSON.parse(get("messages").textContent);
const radios = [...page.querySelectorAll('input[name="model"]')];
const labels = { picco: "BOOX Picco", x4: "Xteink X4" };
const go = get("go"), cancel = get("cancel"), saved = get("saved"), consent = get("consent");
const status = get("status"), progress = get("progress");
const errors = {
  unsupported: "browser", port: "portError", connect: "portError", disconnected: "portError",
  chip: "deviceError", "flash-size": "deviceError", security: "securityError",
  read: "readError", "backup-mismatch": "readError", backup_invalid: "layoutError",
  firmware_fetch: "downloadError", firmware_invalid: "fileError",
  verify: "writeError", write: "writeError", readback_mismatch: "writeError", reset: "resetError",
};
let model = "picco", session, engine, release, action, writing = false;
const serial = window.isSecureContext && typeof navigator.serial?.requestPort === "function";

function lockModels(locked) {
  for (const radio of radios) radio.disabled = locked;
}

function show(step, title, info, { warning, error, button, run, locked = false, canCancel = false } = {}) {
  page.querySelectorAll(".usb-steps li").forEach((item, index) => {
    item.classList.toggle("complete", index < step - 1);
    if (index === step - 1) item.setAttribute("aria-current", "step");
    else item.removeAttribute("aria-current");
  });
  get("title").textContent = title;
  get("info").textContent = info;
  get("warning").hidden = !warning;
  get("warning").querySelector("span").textContent = warning || "";
  get("error").hidden = !error;
  get("error").textContent = error || "";
  get("save").hidden = true;
  saved.parentElement.hidden = consent.parentElement.hidden = true;
  saved.checked = consent.checked = false;
  status.textContent = "";
  progress.hidden = true;
  action = run;
  get("x4").hidden = model !== "x4" || step !== 1;
  go.hidden = !button;
  go.disabled = !run || locked;
  go.querySelector("span").textContent = button || "";
  go.querySelector("svg").toggleAttribute("hidden", run !== connect);
  cancel.hidden = !canCancel;
  if (step > 1 || error) get("title").focus({ preventScroll: true });
}

function onProgress({ phase, done, total }) {
  if (text[phase] && status.textContent !== text[phase]) status.textContent = text[phase];
  const bar = progress.querySelector("progress");
  const known = Number.isFinite(done) && Number.isFinite(total) && total > 0;
  if (known) bar.value = Math.min(100, Math.floor(done * 100 / total));
  else bar.removeAttribute("value");
  progress.querySelector("span").textContent = known ? bar.value + "%" : "";
  progress.hidden = false;
}

function ready() {
  lockModels(false);
  const x4 = model === "x4";
  const warning = x4 ? text.x4Risk : text.risk;
  page.dataset.model = model;
  for (const link of document.querySelectorAll("[data-language]")) link.hash = x4 ? "x4" : "";
  get("x4-help").open = x4;
  get("picco-help").open = !x4;
  get("manual").hidden = x4;
  get("digest").textContent = "";
  if (x4 && (!targets.x4 || (release && !release.MODELS.includes(model)))) {
    show(1, text.x4Blocked, text.x4Wait, {warning});
  } else if (!serial) {
    show(1, text.unsupported, text.browser, {warning});
  } else if (!engine || !release) {
    show(1, text.failed, text.unchanged, {warning, error: text.downloadError, button: text.retry, run: init});
  } else {
    show(1, x4 ? text.x4Ready : text.ready, text.prepare, {
      warning, button: text.connectButton, run: connect,
    });
  }
}

async function finish(cancelled = false) {
  const old = session;
  if (!old) return;
  session = null;
  old.controller.abort();
  try {
    if (!old.device) return;
    if (cancelled) await old.device.abort();
    else await old.device.close();
  } finally {
    old.firmware = null;
  }
}

async function fail(error, step, started = false) {
  const code = error?.code;
  const stopped = code === "cancelled" || error?.name === "NotFoundError" || error?.name === "AbortError";
  await finish().catch(() => {});
  const uncertain = started && !["firmware_invalid", "backup_invalid", "confirmation"].includes(code);
  lockModels(uncertain);
  show(step, stopped && !uncertain ? text.stopped : text.failed,
    code === "reset" ? "" : uncertain ? text.interrupted : text.unchanged, {
      error: stopped && !uncertain ? "" : text[errors[code]] || text.unknownError,
      ...(!uncertain && { button: text.retry, run: ready }),
    });
}

function check(condition, code) {
  if (!condition) throw Object.assign(new Error(code), { code });
}

async function connect() {
  lockModels(true);
  const target = targets[model];
  const current = { controller: new AbortController() };
  session = current;
  try {
    const profile = release.profile(model);
    check(target && profile.pin.version === target.version && profile.pin.sha256 === target.sha256 &&
      profile.pin.chip === target.chip && profile.pin.release_tag === target.release_tag, "firmware_invalid");
    current.device = new engine.PiccoFlasher({ model, onProgress(event) {
      if (session === current) onProgress(event);
    } });
    show(1, labels[model], text.prepare);
    onProgress({phase: "connect"});
    // No await before connect(): the chooser requires the original button activation.
    const info = await current.device.connect();
    if (current !== session) return;
    check(info.chip === target.chip && info.flashBytes === profile.flashBytes, "chip");
    current.flashBytes = info.flashBytes;
    current.label = labels[model] + " · " + (target.release_tag || target.version);
    show(1, current.label, text.prepare, {canCancel: true});
    onProgress({phase: "fetch"});
    current.firmware = await release.loadFirmware({ signal: current.controller.signal, model });
    if (current !== session) return;
    const { manifest } = current.firmware;
    check(manifest.version === target.version && manifest.chip === target.chip &&
      manifest.sha256 === target.sha256 && manifest.release_tag === target.release_tag, "firmware_invalid");
    show(2, text.backupTitle, text.backupInfo, {button: text.backupButton, run: backup, canCancel: true});
    status.textContent = current.label + " · " + info.flashBytes / 1048576 + " MiB";
  } catch (error) {
    if (session === current) await fail(error, 1);
  }
}

async function backup() {
  const current = session;
  show(2, text.backupTitle, text.backupInfo, {canCancel: true});
  onProgress({phase: "backup"});
  try {
    const result = await current.device.backup();
    if (current !== session) return;
    check(result.bytes === current.flashBytes && /^[0-9a-f]{64}$/i.test(result.sha256), "backup_invalid");
    show(2, text.saveTitle, text.saveInfo, {button: text.next, run: review, locked: true, canCancel: true});
    get("save").hidden = false;
    get("digest").textContent = result.sha256;
    saved.disabled = true;
    saved.parentElement.hidden = false;
    get("download").focus({preventScroll: true});
  } catch (error) {
    if (session === current) await fail(error, 2);
  }
}

get("download").addEventListener("click", () => {
  if (!session || action !== review) return;
  try {
    const {blob, filename} = session.device.backupFile();
    check(blob.size === session.flashBytes, "backup_invalid");
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = filename;
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
    saved.disabled = false;
  } catch (error) {
    void fail(error, 2);
  }
});
saved.addEventListener("change", () => { if (action === review) go.disabled = saved.disabled || !saved.checked; });
consent.addEventListener("change", () => { if (action === install) go.disabled = !consent.checked; });

function review() {
  if (saved.disabled || !saved.checked || !session) return;
  try {
    session.device.confirmBackupSaved();
    show(3, text.confirmTitle, model === "x4" ? text.x4Confirm : text.confirmInfo, {
      warning: text.keep, button: text.writeButton, run: install, locked: true, canCancel: true,
    });
    status.textContent = session.label;
    get("consent-label").textContent = model === "x4" ? text.x4Consent : text.consent;
    consent.parentElement.hidden = false;
  } catch (error) {
    void fail(error, 2);
  }
}

async function install() {
  if (!consent.checked || !session || writing) return;
  writing = true;
  const current = session;
  show(3, text.writing, current.label, {warning: text.keep});
  onProgress({phase: "validate"});
  try {
    const result = await current.device.install({...current.firmware, confirmed: true});
    check(result.version === targets[model].version, "verify");
    await finish();
    show(4, text.done, model === "picco" ? text.success : text.x4Success, {button: text.again, run: ready});
    lockModels(false);
  } catch (error) {
    await fail(error, 3, true);
  } finally {
    writing = false;
  }
}

go.addEventListener("click", () => {
  if (go.disabled || !action) return;
  go.disabled = true;
  void action();
});
cancel.addEventListener("click", async () => {
  if (writing || !session) return;
  cancel.hidden = go.disabled = true;
  try {
    await finish(true);
    lockModels(false);
    show(1, text.stopped, text.unchanged, {button: text.again, run: ready});
  } catch (error) {
    await fail(error, 1);
  }
});
for (const radio of radios) radio.addEventListener("change", () => {
  if (radio.checked && !radio.disabled && !session && !writing) {
    model = radio.value;
    history.replaceState(null, "", location.pathname + location.search + (model === "x4" ? "#x4" : ""));
    ready();
  }
});
window.addEventListener("beforeunload", event => {
  if (!session && !writing) return;
  event.preventDefault();
  event.returnValue = true;
});
document.addEventListener("click", event => {
  if (writing && event.target.closest("a")) event.preventDefault();
}, true);
window.addEventListener("pagehide", () => {
  if (!writing) void finish(true).catch(() => {});
});
window.addEventListener("pageshow", event => {
  if (event.persisted) location.reload();
});

async function init() {
  lockModels(true);
  model = location.hash === "#x4" ? "x4" : "picco";
  for (const radio of radios) radio.checked = radio.value === model;
  page.dataset.model = model;
  if (serial) {
    try {
      [engine, release] = await Promise.all([import("./flash.mjs"), import("./verify.mjs")]);
    } catch {
      // Keep the manual guide reachable when a module fails to load.
    }
  }
  ready();
}
void init();

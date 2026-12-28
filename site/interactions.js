// Preserve an in-page destination when changing the website language.
function updateLinks() {
  for (const link of document.querySelectorAll("[data-language]")) {
    link.hash = location.hash;
  }
}
updateLinks();
window.addEventListener("hashchange", updateLinks);

const screens = [...document.querySelectorAll("#picco-display img")];
const caption = document.querySelector(".showcase figcaption");
const device = document.querySelector(".device");
let current = 0;
function show(step) {
  current = (current + step + screens.length) % screens.length;
  screens.forEach((screen, index) => { screen.hidden = index !== current; });
  caption.querySelector("[role=status]").textContent = screens[current].dataset.label;
}
caption.hidden = false;
caption.querySelectorAll("button").forEach(button => {
  button.addEventListener("click", () => show(Number(button.dataset.step)));
});
caption.addEventListener("keydown", (e) => {
  if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
    e.preventDefault();
    show(e.key === "ArrowRight" ? 1 : -1);
  }
});
let start;
device.addEventListener("pointerdown", (e) => {
  if (e.isPrimary && e.button === 0) {
    start = {x: e.clientX, y: e.clientY};
    device.setPointerCapture(e.pointerId);
  }
});
device.addEventListener("pointercancel", () => { start = undefined; });
device.addEventListener("pointerup", (e) => {
  if (!e.isPrimary || !start) return;
  const dx = e.clientX - start.x;
  const dy = e.clientY - start.y;
  start = undefined;
  if (Math.abs(dx) > Math.max(30, Math.abs(dy))) show(dx < 0 ? 1 : -1);
  else if (Math.hypot(dx, dy) < 8) show(1);
});

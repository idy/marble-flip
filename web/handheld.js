const screen = document.querySelector("#canvas");
const shell = screen.closest(".handheld");
const status = document.querySelector("#status");
const chinese = navigator.language.toLowerCase().startsWith("zh");
if (chinese) {
  document.documentElement.lang = "zh-CN";
  status.textContent = "正在加载弹珠翻盘…";
}
function showError(reason) {
  status.hidden = false;
  status.textContent = chinese ? `游戏加载失败：${reason}` : `Could not load Marble Flip. ${reason}`;
}
const { guest } = await import("gizlet-input").catch(error => {
  showError(chinese ? "请检查 /sdk/input/1.js" : "Check that /sdk/input/1.js is available.");
  throw error;
});
const input = guest({ target: screen });
if (input.hosted) {
  document.documentElement.classList.add("hosted");
  screen.tabIndex = -1;
}
const buttons = new Map([...document.querySelectorAll("[data-button]")].map(button => [button.dataset.button, button]));
const gizletButton = { l: "l1", r: "r1" };
const keyLabels = document.querySelector("#key-labels");
const labelTitle = document.querySelector("#key-labels-title");
if (chinese) labelTitle.textContent = "键盘映射";
const keyCaps = { ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Enter: "↵", Space: "␣", Backspace: "⌫" };
const keyCap = code => keyCaps[code] ?? code.replace(/^Key/, "").replace(/^Digit/, "");
for (const [action, button] of buttons) {
  const codes = input.keysFor(gizletButton[action] ?? action);
  const label = document.createElement("kbd");
  label.textContent = codes.map(keyCap).join(" ");
  label.setAttribute("aria-hidden", "true");
  if (codes.length) button.setAttribute("aria-keyshortcuts", codes.join(" "));
  button.append(label);
}
keyLabels.addEventListener("click", event => {
  const shown = shell.classList.toggle("show-keys");
  keyLabels.setAttribute("aria-pressed", String(shown));
  if (event.detail && !input.hosted) screen.focus({ preventScroll: true });
});
function publishViewport() {
  const { width, height } = screen.getBoundingClientRect();
  if (!width || !height) return;
  const pixelRatio = window.devicePixelRatio || 1;
  const previous = window.gizletViewport;
  if (previous && previous.width === width && previous.height === height && previous.pixelRatio === pixelRatio) return;
  const viewport = { width, height, aspectRatio: width / height, pixelRatio, pixelWidth: Math.max(1, Math.round(width * pixelRatio)), pixelHeight: Math.max(1, Math.round(height * pixelRatio)) };
  window.gizletViewport = viewport;
  window.dispatchEvent(new CustomEvent("gizlet:resize", { detail: viewport }));
}
function fitConsole() {
  const body = document.body;
  const style = getComputedStyle(body);
  const width = body.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
  const height = body.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
  const scale = Math.min(width / shell.offsetWidth, height / shell.offsetHeight);
  shell.style.setProperty("--console-scale", String(scale));
  publishViewport();
}
function watchScale() {
  matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`).addEventListener("change", () => {
    publishViewport();
    watchScale();
  }, { once: true });
}
new ResizeObserver(fitConsole).observe(document.body);
window.addEventListener("resize", fitConsole);
fitConsole();
watchScale();

function press(source, action) {
  input.press(source, gizletButton[action] ?? action);
  buttons.get(action)?.classList.add("pressed");
}
function release(source, action) {
  input.release(source);
  buttons.get(action)?.classList.remove("pressed");
}
function pressPointer(event, action, button) {
  if (event.button !== 0) return;
  event.preventDefault();
  if (!input.hosted) screen.focus({ preventScroll: true });
  button.setPointerCapture(event.pointerId);
  press(`pointer-${event.pointerId}`, action);
}
document.addEventListener("pointerdown", event => {
  if (input.hosted || event.pointerType !== "touch" || event.target.closest?.("button,canvas")) return;
  let nearest;
  let bestDistance = Infinity;
  for (const [action, button] of buttons) {
    const rect = button.getBoundingClientRect();
    const dx = event.clientX - (rect.left + rect.width / 2);
    const dy = event.clientY - (rect.top + rect.height / 2);
    const distance = dx * dx + dy * dy;
    if (Math.abs(dx) <= Math.max(22, rect.width / 2) && Math.abs(dy) <= Math.max(22, rect.height / 2) && distance < bestDistance) {
      nearest = [action, button];
      bestDistance = distance;
    }
  }
  if (nearest) pressPointer(event, ...nearest);
}, { passive: false });
for (const [action, button] of buttons) {
  button.addEventListener("pointerdown", event => pressPointer(event, action, button));
  for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) {
    button.addEventListener(type, event => release(`pointer-${event.pointerId}`, action));
  }
  button.addEventListener("click", event => {
    if (event.detail !== 0) return;
    const source = `activate-${action}`;
    press(source, action);
    setTimeout(() => release(source, action), 90);
  });
}
await input.ready;
globalThis.Module = {
  canvas: screen,
  onAbort: showError,
  postRun() {
    const { GLFW } = globalThis.Module;
    window.removeEventListener("keydown", GLFW.onKeydown, true);
    window.removeEventListener("keypress", GLFW.onKeyPress, true);
    window.removeEventListener("keyup", GLFW.onKeyup, true);
    status.hidden = true;
    if (!input.hosted) screen.focus({ preventScroll: true });
  },
};
const game = document.createElement("script");
game.src = "./marble-flip.js";
game.onerror = () => showError("marble-flip.js");
window.addEventListener("unhandledrejection", event => {
  if (!status.hidden) showError(event.reason);
});
document.body.append(game);

import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { chromium } from "playwright";

// scripts/dev.sh passes the SDK directory resolved from the locked input crate.
const sdk = process.argv[2];
const standalone = "/local/marble-flip/";
const hosted = "/play/github.com/idy/marble-flip/test/";
const types = {
  ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript",
  ".wasm": "application/wasm", ".data": "application/octet-stream",
};
const host = `<!doctype html><meta charset="utf-8"><title>Marble Flip player</title>
<link rel="icon" href="data:,">
<style>html,body,iframe{width:100%;height:100%;border:0;margin:0;display:block}</style>
<body tabindex="0">
<iframe name="game" sandbox="allow-scripts allow-pointer-lock" tabindex="-1"></iframe>
<script type="module">
  import { connectFrame } from "/sdk/input/1.js";
  const frame = document.querySelector("iframe");
  window.saved = {};
  window.player = connectFrame(frame, { storage: {
    load: () => saved,
    save(key, value) {
      if (value === null) delete saved[key];
      else saved[key] = value;
    },
  }});
  frame.src = "${hosted}";
</script>`;

const server = createServer(async (request, response) => {
  const origin = `http://127.0.0.1:${server.address().port}`;
  const path = new URL(request.url, origin).pathname;
  if (path === "/") return response.writeHead(302, { Location: standalone }).end();
  if (path === "/player") return response.writeHead(200, { "Content-Type": types[".html"] }).end(host);
  const sdkFile = /^\/sdk\/input\/([\w.-]+\.js)$/.exec(path)?.[1];
  const prefix = [standalone, hosted].find(base => path.startsWith(base));
  const name = sdkFile ?? (prefix && (path.slice(prefix.length) || "index.html"));
  if (!name || !/^[\w.-]+$/.test(name) || !types[extname(name)]) return response.writeHead(404).end();
  const file = sdkFile ? join(sdk, name === "1.js" ? "index.js" : name) : join("dist/web", name);
  try {
    const bytes = await readFile(file);
    const headers = { "Content-Type": types[extname(name)], "Access-Control-Allow-Origin": "*" };
    if (prefix === hosted && name === "index.html") {
      headers["Content-Security-Policy"] = `sandbox allow-scripts allow-pointer-lock; default-src ${origin} data: blob:; script-src ${origin} blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src ${origin} 'unsafe-inline'; base-uri 'none'; form-action 'none'`;
    }
    response.writeHead(200, headers).end(bytes);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

// --serve uses the same SDK, prefix and sandbox as the automated checks.
if (process.argv.includes("--serve")) {
  console.log("Standalone", origin + standalone);
  console.log("Player", origin + "/player");
} else {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_PATH || undefined,
    args: ["--enable-unsafe-swiftshader", "--autoplay-policy=no-user-gesture-required"],
  });
  try {
    await play(browser, false);
    await play(browser, true);
  } finally {
    await browser.close();
    server.close();
  }
}

async function play(browser, embedded) {
  const mode = embedded ? "player" : "standalone";
  const page = await browser.newPage({
    viewport: { width: 560, height: 700 }, deviceScaleFactor: embedded ? 1 : 2,
    locale: "en-US", hasTouch: true,
  });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.on("response", response => {
    if (response.status() >= 400) errors.push(response.status() + " " + response.url());
  });
  page.on("console", item => {
    if (item.type() === "error") errors.push(item.text());
  });
  const capture = process.env.MARBLE_WEB_CAPTURE;
  const shot = async (label) => {
    if (!capture) return;
    await mkdir(capture, { recursive: true });
    await page.screenshot({ path: join(capture, mode + "-" + label + ".png") });
  };
  try {
    await page.goto(origin + (embedded ? "/player" : standalone));
    const game = embedded ? page.frame({ name: "game" }) : page.mainFrame();
    const state = async (expected, timeout = 12_000) => {
      await game.waitForFunction(value => window.marbleState === value, expected, { timeout });
      assert.deepEqual(errors, []);
    };
    // Give the host one frame to publish the press and the guest another to consume it.
    const settle = () => game.evaluate(() => new Promise(resolve =>
      requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))));
    const press = async (key, expected) => {
      await page.keyboard.press(key);
      if (expected) await state(expected);
      await settle();
    };
    const home = async () => {
      await game.locator("#status[hidden]").waitFor({ state: "attached" });
      await state("home");
      await game.waitForFunction(() => gizletInput.active());
    };
    await home();
    assert.equal(await game.evaluate(() => gizletInput.hosted), embedded);
    assert.equal(await game.locator(".grip:visible").count(), embedded ? 0 : 2);
    if (embedded) {
      assert.equal(await game.evaluate(() => globalThis.origin), "null");
      assert.equal(await page.evaluate(() => document.activeElement.tagName), "BODY");
    }
    for (const [width, height] of embedded
      ? [[640, 480], [1280, 720], [1024, 768]]
      : [[560, 700], [1160, 640], [390, 710], [560, 700]]) {
      await page.setViewportSize({ width, height });
      await game.waitForFunction(({ embedded, width, height }) => {
        const canvas = document.querySelector("canvas");
        const box = canvas.getBoundingClientRect();
        const scale = Math.min(width / 560, height / 700);
        const viewport = window.gizletViewport;
        return innerWidth === width && innerHeight === height
          && Math.abs(box.width - (embedded ? width : 512 * scale)) < 1
          && Math.abs(box.height - (embedded ? height : 288 * scale)) < 1
          && viewport.pixelWidth === Math.round(box.width * devicePixelRatio)
          && viewport.pixelHeight === Math.round(box.height * devicePixelRatio)
          && canvas.width === viewport.pixelWidth && canvas.height === viewport.pixelHeight;
      }, { embedded, width, height });
    }
    await shot("home");
    await press("Escape", "home");
    await press("Tab", "home");
    await page.locator(embedded ? "body" : "canvas").focus();
    if (!embedded) {
      await page.locator("#key-labels").click();
      assert.equal(await page.locator("[data-button] kbd:visible").count(), 12);
      assert.match(await page.locator('[data-button="a"] kbd').innerText(), /K/);
    }

    // A language change must survive a reload through either host storage or the guest fallback.
    const saved = () => page.evaluate(() => (window.saved ?? localStorage)["marble.v1"] ?? null);
    const before = await saved();
    await press("KeyO");
    await page.waitForFunction(old => {
      const current = (window.saved ?? localStorage)["marble.v1"];
      return current != null && current !== old;
    }, before);
    const after = await saved();
    if (embedded) {
      const reloaded = page.waitForEvent("framenavigated", frame => frame === game);
      await page.evaluate(() => {
        const frame = document.querySelector("iframe");
        frame.src = frame.src;
      });
      await reloaded;
    } else {
      await page.reload();
    }
    await home();
    assert.equal(await game.evaluate(() => gizletInput.storage.getItem("marble.v1")), after);
    await press("KeyO");
    console.log(mode, "verified SDK input, resizing and storage");

    // Exercise the real on-screen controls as well as the default keyboard mapping.
    if (embedded) {
      await page.evaluate(() => player.press("touch", "a"));
      await state("solo");
      await page.evaluate(() => player.release("touch"));
    } else {
      await page.locator('[data-button="a"]').tap();
      await state("solo");
    }
    await settle();
    await press("KeyP", "pause");
    await press("KeyP", "solo");
    await press("KeyI");
    await press("KeyU");
    await press("KeyK");
    await shot("solo");
    await press("KeyE");
    await press("KeyE");
    await state("results", 90_000);
    await shot("results");
    await press("KeyJ", "home");

    await press("ArrowDown");
    await press("Enter", "lobby");
    if (embedded) {
      await page.evaluate(() => player.setConfig({
        version: 1, keyboard: { a: ["Space", "Enter"], b: ["KeyJ", "Backspace", "KeyK"] },
      }));
      await press("KeyK", "home");
      await page.evaluate(() => player.setConfig(null));
      await press("Enter", "lobby");
    }
    for (let i = 0; i < 3; i++) await press("ArrowRight");
    await shot("lobby");
    await press("KeyP", "party");
    await press("KeyJ", "pause");
    await press("ArrowUp");
    await press("KeyK", "home");
    await press("ArrowDown");
    await press("Enter", "lab");
    await shot("lab");
    assert.deepEqual(errors, []);
    console.log(mode, "completed solo and checked party, pause and lab");
  } catch (error) {
    await shot("failed").catch(() => {});
    const frame = embedded ? page.frame({ name: "game" }) : page.mainFrame();
    const state = await frame?.evaluate(() => window.marbleState).catch(() => undefined);
    console.error(mode, "last state", state, errors);
    throw error;
  } finally {
    await page.close();
  }
}

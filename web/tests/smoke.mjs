// End-to-end smoke test for the interactive test UI: serves web/, drives it
// with a real browser (Playwright + Chromium), and confirms an actual
// encode -> render -> decode round trip works through the compiled WASM
// module -- not a Rust unit test, a genuine in-browser check.
//
// Usage: npm test   (from web/), after `npm install` and `../build.sh`.
// Set CHROMIUM_PATH to reuse a pre-installed Chromium (this repo's own dev
// sandbox has one) instead of downloading one via `npx playwright install`.

import { chromium } from "playwright";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const webDir = path.dirname(path.dirname(fileURLToPath(import.meta.url)));

if (!existsSync(path.join(webDir, "pkg", "qrcode_wasm.js"))) {
  console.error("web/pkg/ is missing -- run web/build.sh first.");
  process.exit(1);
}

const MIME = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };

const server = createServer(async (req, res) => {
  const reqPath = req.url === "/" ? "/index.html" : req.url;
  const filePath = path.join(webDir, decodeURIComponent(reqPath.split("?")[0]));
  try {
    const body = await readFile(filePath);
    res.writeHead(200, { "Content-Type": MIME[path.extname(filePath)] || "application/octet-stream" });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end("not found");
  }
});

await new Promise((resolve) => server.listen(0, resolve));
const { port } = server.address();
const baseUrl = `http://localhost:${port}`;

let failed = false;
function check(label, condition) {
  console.log(`${condition ? "ok " : "FAIL"} - ${label}`);
  if (!condition) failed = true;
}

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
const page = await browser.newPage();
const consoleErrors = [];
page.on("console", (msg) => {
  if (msg.type() === "error") consoleErrors.push(msg.text());
});
page.on("pageerror", (err) => consoleErrors.push(String(err)));

try {
  await page.goto(baseUrl);
  await page.waitForTimeout(300); // initial encode() call on page load

  check("QR preview renders on load", (await page.locator("#qr-preview svg").count()) > 0);

  const testText = "SMOKE TEST 12345 https://example.com";
  await page.fill("#encode-text", testText);
  await page.waitForTimeout(300); // debounce

  const meta = await page.locator("#encode-meta").innerText();
  check("encode metadata shown", /Version \d+/.test(meta));

  check(
    "encode trace shows segments and 8 mask scores",
    (await page.locator("#encode-trace-body .segment-list li").count()) > 0 &&
      (await page.locator("#encode-trace-body .mask-row").count()) === 8,
  );

  // AI Assistant is the vendored local-ai-chat-widget Web Components (see
  // web/vendor/local-ai-chat-widget/); Playwright's default CSS engine
  // pierces open shadow roots, so a locator scoped to the custom element
  // finds its shadow-internal ids directly, even with two <local-ai-chat>
  // instances on the page sharing the same internal ids. This is optional
  // (needs a local model server this sandbox doesn't have) -- just confirm
  // the settings panel and both tabs' chat UI exist and start correctly
  // disabled, not a live chat round trip.
  const settingsPanel = page.locator("local-ai-settings");
  check(
    "AI Assistant settings panel present",
    (await settingsPanel.locator("#endpoint").count()) === 1 &&
      (await settingsPanel.locator("#model").count()) === 1 &&
      (await settingsPanel.locator("#check").count()) === 1,
  );
  const encodeAiChat = page.locator("#encode-ai-chat");
  check(
    "encode AI chat starts disabled until a model is set",
    (await encodeAiChat.locator("#log").count()) === 1 && (await encodeAiChat.locator("#input").isDisabled()),
  );
  check("encode AI clear-chat button present", (await encodeAiChat.locator("#clear").count()) === 1);

  // Rasterize the rendered SVG to a PNG entirely in-page (same technique
  // the "Download PNG" button uses), then feed it back in via the Decode
  // tab's file input -- this exercises the real upload code path, not a
  // shortcut.
  const pngBase64 = await page.evaluate(async () => {
    const svg = document.getElementById("qr-preview").innerHTML;
    const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
    const img = await new Promise((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = reject;
      el.src = url;
    });
    const canvas = document.createElement("canvas");
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    canvas.getContext("2d").drawImage(img, 0, 0);
    URL.revokeObjectURL(url);
    return canvas.toDataURL("image/png").split(",")[1];
  });

  const tmpPng = path.join(webDir, "tests", ".smoke-roundtrip.png");
  await (await import("node:fs/promises")).writeFile(tmpPng, Buffer.from(pngBase64, "base64"));

  await page.click('[data-tab="decode"]');
  await page.setInputFiles("#file-input", tmpPng);
  await page.waitForTimeout(300);

  const decodedText = (await page.locator("#decode-result").isVisible())
    ? await page.locator("#decode-result").innerText()
    : "";
  check("decoded text matches encoded text", decodedText.includes(testText));
  check("no decode error shown", !(await page.locator("#decode-error").isVisible()));

  check(
    "decode trace shows finder-pattern canvas and EC block table",
    (await page.locator("#decode-trace-body canvas.finder-canvas").count()) === 1 &&
      (await page.locator("#decode-trace-body .ec-block-table tbody tr").count()) > 0,
  );
  check("decode AI chat panel present", (await page.locator("#decode-ai-chat").locator("#log").count()) === 1);

  check("no console/page errors", consoleErrors.length === 0);
  if (consoleErrors.length > 0) console.log("  errors:", consoleErrors);

  await (await import("node:fs/promises")).unlink(tmpPng).catch(() => {});
} finally {
  await browser.close();
  server.close();
}

if (failed) {
  console.error("\nSMOKE TEST FAILED");
  process.exit(1);
}
console.log("\nSMOKE TEST PASSED");

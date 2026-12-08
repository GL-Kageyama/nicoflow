import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const html = readFileSync(new URL("./index.html", import.meta.url), "utf8");
const app = readFileSync(new URL("./app.js", import.meta.url), "utf8");
const overlay = readFileSync(new URL("../overlay/main.js", import.meta.url), "utf8");

test("the studio shell has no manual overlay URL input", () => {
  assert.doesNotMatch(html, /manual-overlay-url/);
  assert.doesNotMatch(html, /<iframe[^>]+src=/i);
  assert.match(html, /aria-describedby="manual-url-note"/);
});

test("the preview URL is separate from the authenticated OBS URL", () => {
  assert.doesNotMatch(app, /\boverlayUrl\b/);
  assert.doesNotMatch(app, /server:\s*\{[^}]*token:/);
  assert.match(app, /snapshot\.previewUrl/);
  assert.match(app, /const manualUrl = await invoke\("obs_manual_url"\)/);
  assert.doesNotMatch(app, /manualUrl\.focus|manualUrl\.select/);
});

test("preview websocket authentication never forwards a URL token", () => {
  assert.match(overlay, /location\.pathname === "\/preview"/);
  assert.match(overlay, /if \(preview\) params\.set\("preview", "1"\)/);
  assert.match(overlay, /else if \(query\.get\("token"\)\)/);
});

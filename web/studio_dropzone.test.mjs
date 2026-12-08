import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const html = readFileSync(new URL("./index.html", import.meta.url), "utf8");
const app = readFileSync(new URL("./app.js", import.meta.url), "utf8");
const tauri = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);

test("Tauri leaves HTML5 file drop handling to the studio UI", () => {
  assert.equal(tauri.app.windows[0].dragDropEnabled, false);
  assert.match(app, /addEventListener\("dragover", \(event\) => \{\s+event\.preventDefault\(\)/);
  assert.match(app, /addEventListener\("drop", \(event\) => \{\s+event\.preventDefault\(\)/);
});

test("the hidden file input is outside the clickable dropzone", () => {
  const start = html.indexOf('id="studio-dropzone"');
  assert.notEqual(start, -1);
  let cursor = html.indexOf(">", start) + 1;
  let depth = 1;
  while (cursor < html.length && depth > 0) {
    const open = html.indexOf("<div", cursor);
    const close = html.indexOf("</div>", cursor);
    assert.notEqual(close, -1);
    if (open !== -1 && open < close) {
      depth += 1;
      cursor = open + 4;
    } else {
      depth -= 1;
      cursor = close + 6;
    }
  }
  const dropzone = html.slice(start, cursor);
  assert.doesNotMatch(dropzone, /id="studio-file-input"/);
  assert.match(html.slice(cursor), /id="studio-file-input"/);
  assert.match(app, /studioFileInput\.addEventListener\("click", \(event\) => \{\s+event\.stopPropagation\(\)/);
});

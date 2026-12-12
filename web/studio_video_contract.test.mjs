import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const app = readFileSync(new URL("./app.js", import.meta.url), "utf8");
const html = readFileSync(new URL("./index.html", import.meta.url), "utf8");

test("video preview image and refresh button use distinct IDs", () => {
  const ids = [...html.matchAll(/\bid="([^"]+)"/g)].map((match) => match[1]);
  assert.equal(new Set(ids).size, ids.length);
  assert.match(html, /<button id="studio-video-preview"[^>]*>プレビュー更新<\/button>/);
  assert.match(
    html,
    /<img id="studio-video-preview-image"[^>]*alt="OBS の配信映像プレビュー"/,
  );
  assert.match(
    app,
    /studioVideoPreviewButton: document\.querySelector\("#studio-video-preview"\)/,
  );
  assert.match(
    app,
    /studioVideoPreview: document\.querySelector\("#studio-video-preview-image"\)/,
  );
});

test("video purpose is captured before the action redraw", () => {
  const start = app.indexOf("async function setStudioVideoPurpose()");
  const end = app.indexOf("async function loadStudioVideoTargets", start);
  assert.notEqual(start, -1);
  assert.notEqual(end, -1);

  const handler = app.slice(start, end);
  assert.match(
    handler,
    /const purpose = elements\.studioVideoPurpose\.value;/,
  );
  assert.match(handler, /purpose,\s+baseSceneSelectionId,/);
  assert.match(handler, /VIDEO_TARGET_CATALOG_EXPIRED/);
  assert.match(handler, /loadStudioVideoBaseScenes\(true\)/);
  assert.match(handler, /土台にするシーンを選び直してください/);
  assert.match(handler, /if \(applied\) studioVideoPurposeDirty = false;/);
  assert.doesNotMatch(handler, /purpose: elements\.studioVideoPurpose\.value/);
});

test("video select keeps an in-progress selection across periodic redraws", () => {
  const start = app.indexOf("function renderVideoSelect(");
  const end = app.indexOf("function renderStudioImage(", start);
  assert.notEqual(start, -1);
  assert.notEqual(end, -1);

  const renderer = app.slice(start, end);
  const currentSelection = renderer.indexOf(
    "options.some((item) => item.selectionId === current)",
  );
  const committedSelection = renderer.indexOf(
    "const matchingLabel = selectedLabel",
  );
  assert.notEqual(currentSelection, -1);
  assert.notEqual(committedSelection, -1);
  assert.ok(currentSelection < committedSelection);
});

test("overlay preset is captured before the action redraw", () => {
  const start = app.indexOf("async function changeStudioVideoPreset()");
  const end = app.indexOf("async function acceptStudioVideoTerms", start);
  assert.notEqual(start, -1);
  assert.notEqual(end, -1);

  const handler = app.slice(start, end);
  assert.match(
    handler,
    /const preset = elements\.studioVideoPreset\.value;/,
  );
  assert.match(handler, /invoke\("studio_video_set_overlay_preset", \{\s+preset,/);
  assert.doesNotMatch(handler, /preset: elements\.studioVideoPreset\.value/);
});

test("video target changes re-evaluate role actions", () => {
  const start = app.indexOf("elements.studioVideoMuted.addEventListener");
  const end = app.indexOf("elements.studioSlotSelect.addEventListener", start);
  assert.notEqual(start, -1);
  assert.notEqual(end, -1);

  const bindings = app.slice(start, end);
  for (const element of [
    "studioVideoPrimary",
    "studioVideoOverlay",
    "studioVideoMicrophone",
  ]) {
    assert.match(bindings, new RegExp(`elements\\.${element},`));
  }
  assert.match(
    bindings,
    /select\.addEventListener\("change", renderStudioVideo\)/,
  );
});

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const app = readFileSync(new URL("./app.js", import.meta.url), "utf8");

test("long-running studio preparation does not lock recovery or the feature switch", () => {
  const toggleStart = app.indexOf("async function toggleStudioEnabled()");
  const prepareStart = app.indexOf("async function prepareStudioAfterEnable()");
  const toggleEnd = app.indexOf("async function showObsRecovery()", toggleStart);
  assert.notEqual(toggleStart, -1);
  assert.notEqual(prepareStart, -1);
  assert.notEqual(toggleEnd, -1);

  const toggle = app.slice(toggleStart, toggleEnd);
  assert.doesNotMatch(toggle, /await invoke\("studio_prepare"\)/);
  assert.match(toggle, /void prepareStudioAfterEnable\(\)/);
});

test("OBS show recovery bypasses the general studio action lock", () => {
  assert.match(
    app,
    /elements\.studioShowButton\.addEventListener\("click", showObsRecovery\)/,
  );
  assert.match(
    app,
    /async function showObsRecovery\(\) \{\s+if \(!canRecoverObs\(studio, studioRecoveryBusy\)\) return;/,
  );
  const recoveryStart = app.indexOf("async function showObsRecovery()");
  const recoveryEnd = app.indexOf("function selectStudioSlot()", recoveryStart);
  assert.notEqual(recoveryEnd, -1);
  assert.doesNotMatch(
    app.slice(recoveryStart, recoveryEnd),
    /await refreshStudio\(\)/,
  );
  assert.match(
    app.slice(recoveryStart, recoveryEnd),
    /Promise\.race\([\s\S]*window\.setTimeout\([\s\S]*3000/,
  );
});

import assert from "node:assert/strict";
import test from "node:test";
import { clearMeasureCache, measureRuns, runsKey } from "./measure.js";

const style = {
  fontSize: 40,
  family: "test-font",
  weight: 700,
  letterSpacing: 2,
};

const measurer = (text) => text.length * 10;

test("runsKey distinguishes text from emoji", () => {
  const key = runsKey([
    { type: "text", text: "a" },
    { type: "emoji", url: "https://example.test/e.png", label: ":e:" },
  ]);
  assert.equal(key, "t:a|e");
});

test("measureRuns adds text width, emoji width and letter spacing", () => {
  clearMeasureCache();
  const width = measureRuns(
    [
      { type: "text", text: "ab" },
      { type: "emoji", url: "https://example.test/e.png", label: ":e:" },
      { type: "text", text: "c" },
    ],
    style,
    measurer,
  );
  assert.equal(width, 20 + 40 + 10 + 3 * 2);
});

test("measureRuns uses a cache for identical requests", () => {
  clearMeasureCache();
  let calls = 0;
  const countingMeasurer = (text) => {
    calls += 1;
    return measurer(text);
  };
  const runs = [{ type: "text", text: "same" }];
  measureRuns(runs, style, countingMeasurer);
  measureRuns(runs, style, countingMeasurer);
  assert.equal(calls, 1);
});

test("measureRuns handles an emoji-only run as one em", () => {
  clearMeasureCache();
  const width = measureRuns(
    [{ type: "emoji", url: "https://example.test/e.png", label: ":e:" }],
    { ...style, letterSpacing: 0 },
    measurer,
  );
  assert.equal(width, style.fontSize);
});

test("measureRuns treats non-positive font sizes as one pixel", () => {
  clearMeasureCache();
  const width = measureRuns(
    [{ type: "text", text: "a" }],
    { ...style, fontSize: 0, letterSpacing: 0 },
    measurer,
  );
  assert.equal(width, 10);
});

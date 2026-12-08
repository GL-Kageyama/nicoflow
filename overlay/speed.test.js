import assert from "node:assert/strict";
import test from "node:test";
import { LONG_COMMENT_REFERENCE_RATIO, scrollDurationMs } from "./speed.js";

const WIDTH = 1920;
const BASE = 5800;

test("short comments keep the configured scroll duration", () => {
  assert.equal(
    scrollDurationMs({
      viewportWidth: WIDTH,
      contentWidth: 300,
      baseDurationMs: BASE,
    }),
    BASE,
  );
});

test("long comments keep the reference comment's pixels-per-second speed", () => {
  const contentWidth = 3000;
  const duration = scrollDurationMs({
    viewportWidth: WIDTH,
    contentWidth,
    baseDurationMs: BASE,
  });
  const referenceWidth = WIDTH * LONG_COMMENT_REFERENCE_RATIO;
  const referenceSpeed = (WIDTH + referenceWidth) / BASE;
  const longSpeed = (WIDTH + contentWidth) / duration;

  assert.ok(duration > BASE);
  assert.ok(Math.abs(longSpeed - referenceSpeed) < 0.1);
});

test("an explicit command duration still overrides the adaptive timing", () => {
  assert.equal(
    scrollDurationMs({
      viewportWidth: WIDTH,
      contentWidth: 5000,
      baseDurationMs: BASE,
      overrideDurationMs: 8000,
    }),
    8000,
  );
});

test("invalid optional values fall back without stopping the overlay", () => {
  assert.equal(
    scrollDurationMs({
      viewportWidth: -1,
      contentWidth: Number.NaN,
      baseDurationMs: 0,
      referenceWidthRatio: Number.NaN,
    }),
    6000,
  );
});

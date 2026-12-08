import assert from "node:assert/strict";
import test from "node:test";
import {
  CONGESTION_MIN_SCALE,
  congestionDurationMs,
} from "./congestion.js";

const BASE = 12_000;

test("normal queue depth keeps the requested duration", () => {
  for (const queueDepth of [0, 1, 2, 3]) {
    assert.equal(
      congestionDurationMs({
        durationMs: BASE,
        queueDepth,
        backlogMax: 50,
      }),
      BASE,
    );
  }
});

test("queue pressure shortens duration gradually", () => {
  const light = congestionDurationMs({
    durationMs: BASE,
    queueDepth: 6,
    backlogMax: 50,
  });
  const heavy = congestionDurationMs({
    durationMs: BASE,
    queueDepth: 14,
    backlogMax: 50,
  });
  const maximum = congestionDurationMs({
    durationMs: BASE,
    queueDepth: 20,
    backlogMax: 50,
  });

  assert.ok(light < BASE);
  assert.ok(heavy < light);
  assert.ok(maximum < heavy);
});

test("maximum pressure is capped at the conservative floor", () => {
  const expected = Math.round(BASE * CONGESTION_MIN_SCALE);
  for (const queueDepth of [20, 35, 500]) {
    assert.equal(
      congestionDurationMs({
        durationMs: BASE,
        queueDepth,
        backlogMax: 50,
      }),
      expected,
    );
  }
});

test("a small backlog reaches the congestion floor sooner", () => {
  assert.equal(
    congestionDurationMs({
      durationMs: BASE,
      queueDepth: 5,
      backlogMax: 5,
    }),
    Math.round(BASE * CONGESTION_MIN_SCALE),
  );
});

test("an explicit command duration is never adjusted", () => {
  assert.equal(
    congestionDurationMs({
      durationMs: BASE,
      queueDepth: 50,
      backlogMax: 50,
      overrideDurationMs: 8000,
    }),
    8000,
  );
});

test("invalid pressure inputs fall back without producing invalid timing", () => {
  assert.equal(
    congestionDurationMs({
      durationMs: Number.NaN,
      queueDepth: Number.NaN,
      backlogMax: Number.NaN,
      minScale: Number.NaN,
      onsetDepth: Number.NaN,
      fullDepth: Number.NaN,
    }),
    6000,
  );
});

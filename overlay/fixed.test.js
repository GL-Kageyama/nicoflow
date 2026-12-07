import assert from "node:assert/strict";
import test from "node:test";
import { FixedManager } from "./fixed.js";

const H = 1080;
const h = 54;

test("ue fixed comments occupy successive rows", () => {
  const fixed = new FixedManager();
  assert.deepEqual(
    fixed.place({ id: "a", pos: "ue", now: 0, duration: 1000, H, h }),
    { y: 0, h },
  );
  assert.deepEqual(
    fixed.place({ id: "b", pos: "ue", now: 0, duration: 1000, H, h }),
    { y: 54, h },
  );
  assert.deepEqual(
    fixed.place({ id: "c", pos: "ue", now: 0, duration: 1000, H, h }),
    { y: 108, h },
  );
});

test("shita fixed comments grow upward", () => {
  const fixed = new FixedManager();
  assert.deepEqual(
    fixed.place({ id: "a", pos: "shita", now: 0, duration: 1000, H, h }),
    { y: H - h, h },
  );
  assert.deepEqual(
    fixed.place({ id: "b", pos: "shita", now: 0, duration: 1000, H, h }),
    { y: H - h * 2, h },
  );
});

test("naka fixed comments have one centered slot", () => {
  const fixed = new FixedManager();
  assert.deepEqual(
    fixed.place({ id: "a", pos: "naka", now: 0, duration: 1000, H, h }),
    { y: Math.floor((H - h) / 2), h },
  );
  const replacement = fixed.place({
    id: "b",
    pos: "naka",
    now: 100,
    duration: 1000,
    H,
    h,
  });
  assert.deepEqual(replacement, { y: Math.floor((H - h) / 2), h });
  assert.equal(fixed.items[0].id, "b");
});

test("the oldest fixed comment is replaced when rows are full", () => {
  const fixed = new FixedManager();
  fixed.place({ id: "a", pos: "ue", now: 0, duration: 500, H, h });
  fixed.place({ id: "b", pos: "ue", now: 0, duration: 1000, H, h });
  fixed.place({ id: "c", pos: "ue", now: 0, duration: 1500, H, h });
  const result = fixed.place({
    id: "d",
    pos: "ue",
    now: 100,
    duration: 2000,
    H,
    h,
  });
  assert.deepEqual(result, { y: 0, h });
  assert.ok(fixed.items.some((item) => item.id === "d"));
  assert.ok(!fixed.items.some((item) => item.id === "a"));
});

test("expired items are reaped", () => {
  const fixed = new FixedManager();
  fixed.place({ id: "a", pos: "ue", now: 0, duration: 1000, H, h });
  fixed.reap(1001);
  assert.equal(fixed.items.length, 0);
});

test("remove and shiftAll update the reservation", () => {
  const fixed = new FixedManager();
  fixed.place({ id: "a", pos: "ue", now: 0, duration: 1000, H, h });
  fixed.shiftAll(500);
  assert.equal(fixed.items[0].until, 1500);
  fixed.remove("a");
  assert.equal(fixed.items.length, 0);
});

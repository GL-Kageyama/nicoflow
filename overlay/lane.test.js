import assert from "node:assert/strict";
import test from "node:test";
import { clearanceMs, LaneAllocator } from "./lane.js";

const W = 1920;
const GAP = 24;

function close(actual, expected, epsilon = 0.5) {
  assert.ok(
    Math.abs(actual - expected) <= epsilon,
    `expected ${actual} to be within ${epsilon} of ${expected}`,
  );
}

test("clearance: equal widths and durations", () => {
  const actual = clearanceMs({ w: 100, d: 6000 }, { w: 100, d: 6000 }, W, GAP);
  close(actual, 368.32);
});

test("clearance: wider previous comment is limited by a", () => {
  const actual = clearanceMs({ w: 1000, d: 6000 }, { w: 100, d: 6000 }, W, GAP);
  close(actual, 2126.08);
});

test("clearance: wider next comment is limited by b", () => {
  const actual = clearanceMs({ w: 100, d: 6000 }, { w: 1000, d: 6000 }, W, GAP);
  close(actual, 2104.1);
});

test("clearance: faster previous comment uses b", () => {
  const previous = { w: 100, d: 3000 };
  const next = { w: 100, d: 6000 };
  const a = (previous.d * previous.w) / (W + previous.w);
  const b = previous.d - (W * next.d) / (W + next.w);
  assert.ok(b < a, "the first term should be the limiting value");
  close(clearanceMs(previous, next, W, GAP), 219.8);
});

test("clearance: exactly at and one millisecond before the boundary", () => {
  const prev = { w: 100, d: 6000 };
  const next = { w: 100, d: 6000 };
  const delta = clearanceMs(prev, next, W, GAP);
  assert.ok(delta - 1 < delta);
});

test("lane allocation: exact boundary succeeds and -1ms fails", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 1,
    gap: GAP,
  });
  const prev = { w: 100, d: 6000 };
  const next = { w: 100, d: 6000 };
  const start = 1000;
  assert.equal(lanes.tryPlace(start, prev.w, prev.d), 0);
  const delta = clearanceMs(prev, next, W, GAP);
  assert.equal(lanes.tryPlace(start + delta - 1, next.w, next.d), null);
  assert.equal(lanes.tryPlace(start + delta, next.w, next.d), 0);
});

test("lane allocation: empty allocator places in the first lane", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 3,
    gap: GAP,
  });
  assert.equal(lanes.tryPlace(0, 100, 6000), 0);
});

test("lane allocation: span two starts after an occupied first lane", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 4,
    gap: GAP,
  });
  assert.equal(lanes.tryPlace(1000, 100, 6000), 0);
  assert.equal(lanes.tryPlace(1000, 100, 6000, 2), 1);
});

test("lane allocation: a span that does not fit returns null", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 2,
    gap: GAP,
  });
  assert.equal(lanes.tryPlace(0, 100, 6000, 3), null);
});

test("lane allocation: band reservation blocks overlapping lanes", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 4,
    gap: GAP,
  });
  lanes.blockBand(0, 107, 6000);
  close(lanes.tryPlace(0, 100, 6000), 3, 0.01);
});

test("lane allocation: shiftAll moves comments and reservations", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 1,
    gap: GAP,
  });
  lanes.blockBand(0, 53, 1000);
  lanes.shiftAll(5000);
  assert.equal(lanes.tryPlace(5999, 100, 6000), null);
  assert.equal(lanes.tryPlace(6000, 100, 6000), 0);
});

test("lane allocation: clearBlockedBands releases only fixed reservations", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 2,
    gap: GAP,
  });
  lanes.tryPlace(0, 100, 6000);
  lanes.blockBand(0, 53, 10000);
  assert.equal(lanes.tryPlace(9999, 100, 6000), 1);
  lanes.clearBlockedBands();
  assert.equal(lanes.tryPlace(10000, 100, 6000), 0);
});

test("lane allocation: configure preserves existing lane history", () => {
  const lanes = new LaneAllocator({
    width: W,
    lineHeight: 53,
    laneCount: 2,
    gap: GAP,
  });
  lanes.tryPlace(1000, 100, 6000);
  lanes.configure({ laneCount: 3, lineHeight: 60 });
  assert.equal(lanes.laneCount, 3);
  assert.equal(lanes.tryPlace(1100, 100, 6000), 1);
});

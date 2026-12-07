import assert from "node:assert/strict";
import test from "node:test";
import {
  pinDurationMs,
  pinTextColor,
  scrollDecorationWidth,
  tierForColor,
} from "./superchat.js";

test("superchat tiers are inferred from normalized background colors", () => {
  assert.equal(tierForColor("#1565C0"), 1);
  assert.equal(tierForColor(" #00C853 "), 3);
  assert.equal(tierForColor("#E62117"), 7);
  assert.equal(tierForColor("#123456"), 2);
  assert.equal(tierForColor(null), 2);
});

test("superchat pin duration grows by tier and respects maxPinMs", () => {
  assert.equal(pinDurationMs({ color: "#1565c0" }, { maxPinMs: 60000 }), 6000);
  assert.equal(pinDurationMs({ color: "#ffd600" }, { maxPinMs: 60000 }), 18000);
  assert.equal(pinDurationMs({ color: "#e62117" }, { maxPinMs: 20000 }), 20000);
  assert.equal(pinDurationMs({ color: "invalid" }, { maxPinMs: 60000 }), 10000);
});

test("superchat scroll foreground stays readable on tier colors", () => {
  assert.equal(pinTextColor("#1565c0"), "#ffffff");
  assert.equal(pinTextColor("#ffd600"), "#101014");
  assert.equal(pinTextColor("#e62117"), "#ffffff");
  assert.equal(pinTextColor("not-a-color"), "#ffffff");
});

test("scroll superchats reserve their horizontal decoration width", () => {
  const comment = { superchat: { color: "#1565c0" } };
  assert.equal(scrollDecorationWidth(50, comment, "scroll"), 28);
  assert.equal(scrollDecorationWidth(50, comment, "pin"), 0);
  assert.equal(scrollDecorationWidth(50, { superchat: null }, "scroll"), 0);
});

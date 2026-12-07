import assert from "node:assert/strict";
import test from "node:test";
import { buildDemoScript, MockSource } from "./mock.js";

test("demo contains exactly 60 deterministic comments in 30 seconds", () => {
  const first = buildDemoScript();
  const second = buildDemoScript();
  assert.equal(first.length, 60);
  assert.equal(new Set(first.map((entry) => entry.comment.id)).size, 60);
  assert.ok(first[first.length - 1].at < 30000);
  assert.deepEqual(first, second);
});

test("demo starts with the specified five comments", () => {
  const script = buildDemoScript();
  assert.deepEqual(
    script.slice(0, 5).map((entry) => [entry.at, entry.comment.text]),
    [
      [0, "こんにちは！"],
      [300, "www"],
      [600, "888888888888"],
      [900, "/big ここ見て"],
      [1200, "初見です"],
    ],
  );
});

test("demo has three deterministic superchats", () => {
  const superchats = buildDemoScript()
    .filter((entry) => entry.comment.superchat)
    .map((entry) => entry.comment.superchat.amountText);
  assert.deepEqual(superchats, ["¥500", "¥5,000", "¥10,000"]);
});

test("MockSource releases due comments in schedule order", () => {
  const source = new MockSource([
    {
      at: 100,
      comment: {
        id: "mock:1",
        text: "a",
        receivedAt: 0,
        runs: [{ type: "text", text: "a" }],
      },
    },
    {
      at: 250,
      comment: {
        id: "mock:2",
        text: "b",
        receivedAt: 0,
        runs: [{ type: "text", text: "b" }],
      },
    },
  ]);
  const emitted = [];
  source.start(1000);
  assert.equal(source.tick(1099, (event) => emitted.push(event)), false);
  assert.equal(source.tick(1101, (event) => emitted.push(event)), false);
  assert.equal(source.tick(1251, (event) => emitted.push(event)), true);
  assert.deepEqual(emitted.map((event) => event.id), ["mock:1", "mock:2"]);
  assert.deepEqual(emitted.map((event) => event.receivedAt), [1100, 1250]);
});

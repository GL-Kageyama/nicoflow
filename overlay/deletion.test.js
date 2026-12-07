import assert from "node:assert/strict";
import test from "node:test";
import { collectDeleteTargets, rememberLimited } from "./deletion.js";

function comment(id, authorId) {
  return { id, author: { id: authorId } };
}

function stateForDeletion() {
  return {
    active: new Map([
      ["scroll:1", { comment: comment("scroll:1", "author:1") }],
      ["scroll:2", { comment: comment("scroll:2", "author:2") }],
    ]),
    queue: [comment("queue:1", "author:1")],
    pins: [
      { id: "pin:1", authorId: "author:1" },
      { id: "pin:2", authorId: "author:2" },
    ],
    pinQueue: [comment("pinQueue:1", "author:1")],
    fixedActive: new Map([
      ["fixed:1", { pos: "ue", authorId: "author:1" }],
    ]),
  };
}

test("delete targets cover scroll, queue, pin and fixed locations", () => {
  const state = stateForDeletion();
  assert.deepEqual(collectDeleteTargets(state, { id: "scroll:1" }).allIds, new Set(["scroll:1"]));
  assert.deepEqual(collectDeleteTargets(state, { id: "queue:1" }).allIds, new Set(["queue:1"]));
  assert.deepEqual(collectDeleteTargets(state, { id: "pin:1" }).allIds, new Set(["pin:1"]));
  assert.deepEqual(collectDeleteTargets(state, { id: "fixed:1" }).allIds, new Set(["fixed:1"]));
});

test("deleteAuthor targets every location for the author", () => {
  const targets = collectDeleteTargets(stateForDeletion(), { authorId: "author:1" });
  assert.deepEqual(targets.activeIds, ["scroll:1"]);
  assert.deepEqual(targets.queueIds, ["queue:1"]);
  assert.deepEqual(targets.pinIds, ["pin:1"]);
  assert.deepEqual(targets.pinQueueIds, ["pinQueue:1"]);
  assert.deepEqual(targets.fixedIds, ["fixed:1"]);
});

test("limited tombstones retain only the newest values", () => {
  const values = new Set();
  rememberLimited(values, "a", 2);
  rememberLimited(values, "b", 2);
  rememberLimited(values, "a", 2);
  rememberLimited(values, "c", 2);
  assert.deepEqual([...values], ["a", "c"]);
});

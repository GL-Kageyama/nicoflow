import assert from "node:assert/strict";
import test from "node:test";
import { safeEmojiUrl } from "./render.js";

test("safeEmojiUrl accepts HTTPS YouTube image hosts", () => {
  assert.equal(
    safeEmojiUrl("https://yt3.ggpht.com/example=w24-h24"),
    "https://yt3.ggpht.com/example=w24-h24",
  );
  assert.equal(
    safeEmojiUrl("https://www.youtube.com/example.png"),
    "https://www.youtube.com/example.png",
  );
});

test("safeEmojiUrl rejects HTTP, lookalike hosts and invalid URLs", () => {
  assert.equal(safeEmojiUrl("http://yt3.ggpht.com/a.png"), null);
  assert.equal(safeEmojiUrl("https://ggpht.com.evil.test/a.png"), null);
  assert.equal(safeEmojiUrl("javascript:alert(1)"), null);
  assert.equal(safeEmojiUrl(""), null);
});

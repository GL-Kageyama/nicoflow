import assert from "node:assert/strict";
import test from "node:test";
import {
  isEmojiGrapheme,
  safeEmojiUrl,
  splitEmojiText,
} from "./render.js";

test("safeEmojiUrl accepts HTTPS YouTube image hosts", () => {
  assert.equal(
    safeEmojiUrl("https://yt3.ggpht.com/example=w24-h24"),
    "https://yt3.ggpht.com/example=w24-h24",
  );
  assert.equal(
    safeEmojiUrl("https://www.youtube.com/example.png"),
    "https://www.youtube.com/example.png",
  );
  assert.equal(
    safeEmojiUrl("https://fonts.gstatic.com/s/e/notoemoji/latest/1f332/512.png"),
    "https://fonts.gstatic.com/s/e/notoemoji/latest/1f332/512.png",
  );
});

test("safeEmojiUrl rejects HTTP, lookalike hosts and invalid URLs", () => {
  assert.equal(safeEmojiUrl("http://yt3.ggpht.com/a.png"), null);
  assert.equal(safeEmojiUrl("https://ggpht.com.evil.test/a.png"), null);
  assert.equal(safeEmojiUrl("javascript:alert(1)"), null);
  assert.equal(safeEmojiUrl(""), null);
});

test("splitEmojiText preserves Unicode emoji grapheme clusters", () => {
  assert.deepEqual(splitEmojiText("応援😀👍🏽👨‍👩‍👧‍👦🇯🇵！"), [
    { text: "応援", emoji: false },
    { text: "😀👍🏽👨‍👩‍👧‍👦🇯🇵", emoji: true },
    { text: "！", emoji: false },
  ]);
  assert.deepEqual(splitEmojiText("1️⃣ #️⃣ ©️"), [
    { text: "1️⃣", emoji: true },
    { text: " ", emoji: false },
    { text: "#️⃣", emoji: true },
    { text: " ", emoji: false },
    { text: "©️", emoji: true },
  ]);
});

test("isEmojiGrapheme distinguishes emoji from shortcode labels", () => {
  assert.equal(isEmojiGrapheme("😀"), true);
  assert.equal(isEmojiGrapheme("👍🏽"), true);
  assert.equal(isEmojiGrapheme("👨‍👩‍👧‍👦"), true);
  assert.equal(isEmojiGrapheme("🇯🇵"), true);
  assert.equal(isEmojiGrapheme(":nico:"), false);
});

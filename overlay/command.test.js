import assert from "node:assert/strict";
import test from "node:test";
import { parse } from "./command.js";

const enabled = {
  enabled: true,
  prefix: "/",
  allow: ["big", "small", "ue", "shita", "naka", "@", "color", "red", "blue"],
};

test("disabled commands leave the text untouched", () => {
  const result = parse("/big 草", { enabled: false });
  assert.equal(result.text, "/big 草");
  assert.equal(result.spec.size, null);
});

test("multiple commands are parsed in order", () => {
  const result = parse("/big /red /@8 草", enabled);
  assert.deepEqual(result.spec, {
    size: "big",
    position: null,
    color: "red",
    durationMs: 8000,
  });
  assert.equal(result.text, "草");
});

test("unknown commands remain in the body", () => {
  const result = parse("/big /unknown 草", enabled);
  assert.equal(result.text, "/unknown 草");
  assert.equal(result.spec.size, "big");
});

test("URL-like comments are not treated as commands", () => {
  const text = "/watch?v=abc";
  const result = parse(text, enabled);
  assert.equal(result.text, text);
});

test("fixed-position commands are recognized", () => {
  assert.equal(parse("/ue 上", enabled).spec.position, "ue");
  assert.equal(parse("/shita 下", enabled).spec.position, "shita");
  assert.equal(parse("/naka 中", enabled).spec.position, "naka");
});

test("custom color accepts only six-digit hex", () => {
  assert.equal(parse("/color #12AF9c 草", enabled).spec.color, "#12af9c");
  assert.equal(parse("/color #fff 草", enabled).text, "/color #fff 草");
});

test("a command-only comment leaves an empty body", () => {
  const result = parse("/small", enabled);
  assert.equal(result.spec.size, "small");
  assert.equal(result.text, "");
});

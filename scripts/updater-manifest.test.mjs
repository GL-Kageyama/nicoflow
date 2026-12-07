import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  buildManifest,
  discoverUpdaterArtifacts,
} from "./updater-manifest.mjs";

test("manifest targets both macOS architectures and Windows x64", () => {
  const directory = mkdtempSync(join(tmpdir(), "nicoflow-manifest-"));
  try {
    const macos = join(directory, "macos", "NicoFlow.app.tar.gz");
    const windows = join(
      directory,
      "windows",
      "NicoFlow_0.2.0_x64-setup.exe",
    );
    mkdirSync(join(directory, "macos"));
    mkdirSync(join(directory, "windows"));
    writeFileSync(macos, "archive");
    writeFileSync(`${macos}.sig`, "mac-signature\n");
    writeFileSync(windows, "installer");
    writeFileSync(`${windows}.sig`, "windows-signature\n");

    const artifacts = discoverUpdaterArtifacts(directory);
    const manifest = buildManifest({
      version: "0.2.0",
      notes: " changes \n",
      baseUrl: "https://example.com/releases/download/v0.2.0",
      artifacts,
      publishedAt: new Date("2026-12-08T00:00:00.000Z"),
    });

    assert.deepEqual(Object.keys(manifest.platforms), [
      "darwin-aarch64",
      "darwin-x86_64",
      "windows-x86_64",
    ]);
    assert.equal(
      manifest.platforms["darwin-aarch64"].url,
      "https://example.com/releases/download/v0.2.0/NicoFlow.app.tar.gz",
    );
    assert.equal(manifest.platforms["darwin-aarch64"].signature, "mac-signature");
    assert.equal(
      manifest.platforms["darwin-x86_64"].url,
      manifest.platforms["darwin-aarch64"].url,
    );
    assert.equal(
      manifest.platforms["windows-x86_64"].signature,
      "windows-signature",
    );
    assert.equal(manifest.notes, "changes");
    assert.equal(manifest.pub_date, "2026-12-08T00:00:00.000Z");
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

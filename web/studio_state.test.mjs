import test from "node:test";
import assert from "node:assert/strict";

import {
  EMPTY_STUDIO_STATE,
  canApplyImage,
  canRecoverObs,
  createStudioState,
  isSupportedStudioImageFile,
  reduceStudioEvent,
  studioHistoryRenderKey,
  studioImagePresentation,
} from "./studio_state.js";

test("studio reducer keeps the newest revision", () => {
  const first = reduceStudioEvent(EMPTY_STUDIO_STATE, {
    revision: 4,
    snapshot: {
      revision: 4,
      enabled: true,
      obs: { phase: "ready" },
    },
  });
  const stale = reduceStudioEvent(first, {
    revision: 3,
    snapshot: {
      revision: 3,
      enabled: false,
      obs: { phase: "stopped" },
    },
  });
  assert.equal(stale.revision, 4);
  assert.equal(stale.obs.phase, "ready");

  const newer = reduceStudioEvent(stale, {
    revision: 5,
    snapshot: {
      revision: 5,
      enabled: true,
      stream: { phase: "live", elapsedMs: 9000 },
    },
  });
  assert.equal(newer.revision, 5);
  assert.equal(newer.stream.phase, "live");
  assert.equal(newer.obs.phase, "ready");
});

test("studio reducer accepts the initial snapshot at revision zero", () => {
  const initial = reduceStudioEvent(EMPTY_STUDIO_STATE, {
    revision: 0,
    snapshot: {
      revision: 0,
      enabled: true,
      obs: { phase: "ready" },
    },
  });
  assert.equal(initial.revision, 0);
  assert.equal(initial.enabled, true);
  assert.equal(initial.obs.phase, "ready");
});

test("studio snapshot supplies defaults without changing newer revisions", () => {
  const state = createStudioState({
    revision: 8,
    enabled: true,
    image: { apply: { kind: "applying", slotId: "main" } },
  });
  assert.equal(state.revision, 8);
  assert.equal(state.obs.phase, "stopped");
  assert.equal(state.image.apply.kind, "applying");
});

test("image apply is disabled while the active slot is busy", () => {
  const studio = {
    enabled: true,
    image: {
      activeSlotId: "main",
      apply: { kind: "applying", slotId: "main" },
    },
  };
  assert.equal(canApplyImage(studio), false);
  assert.equal(
    canApplyImage({
      ...studio,
      image: { ...studio.image, apply: { kind: "applied", slotId: "main" } },
    }),
    true,
  );
});

test("OBS recovery remains available while another studio action is busy", () => {
  const enabled = { enabled: true };
  assert.equal(canRecoverObs(enabled, false), true);
  assert.equal(canRecoverObs(enabled, true), false);
  assert.equal(canRecoverObs({ enabled: false }, false), false);
});

test("studio image files accept PNG and JPEG MIME or extension fallbacks", () => {
  assert.equal(
    isSupportedStudioImageFile({ name: "image.bin", type: "image/png" }),
    true,
  );
  assert.equal(
    isSupportedStudioImageFile({ name: "image.JPEG", type: "" }),
    true,
  );
  assert.equal(
    isSupportedStudioImageFile({ name: "image.jpg", type: "application/octet-stream" }),
    true,
  );
  assert.equal(
    isSupportedStudioImageFile({ name: "image.gif", type: "image/gif" }),
    false,
  );
});

test("studio image presentation reflects import and apply phases", () => {
  const slot = { current: { id: "asset" } };
  assert.deepEqual(studioImagePresentation(slot, { kind: "importing" }, false), {
    label: "取り込み中",
    state: "busy",
  });
  assert.deepEqual(studioImagePresentation(slot, { kind: "applying" }, false), {
    label: "適用中",
    state: "busy",
  });
  assert.deepEqual(studioImagePresentation(slot, { kind: "applied" }, false), {
    label: "適用済み",
    state: "applied",
  });
});

test("studio image presentation reports failed and uncertain honestly", () => {
  const slot = { current: { id: "asset" } };
  assert.deepEqual(studioImagePresentation(slot, { kind: "failed" }, false), {
    label: "失敗",
    state: "error",
  });
  assert.deepEqual(studioImagePresentation(slot, { kind: "uncertain" }, false), {
    label: "要確認",
    state: "error",
  });
});

test("studio history render key ignores unrelated live duration updates", () => {
  const slot = {
    id: "main",
    currentAssetId: "asset-2",
    history: [
      {
        assetId: "asset-2",
        originalName: "second.png",
        width: 800,
        height: 600,
        appliedAt: "2026-12-09T00:00:02Z",
      },
      {
        assetId: "asset-1",
        originalName: "first.png",
        width: 400,
        height: 300,
        appliedAt: "2026-12-09T00:00:01Z",
      },
    ],
  };
  const initial = studioHistoryRenderKey(slot, false, "applied");
  assert.equal(studioHistoryRenderKey(slot, false, "applied"), initial);
  assert.notEqual(studioHistoryRenderKey(slot, true, "applied"), initial);
  assert.notEqual(
    studioHistoryRenderKey(
      { ...slot, currentAssetId: "asset-1" },
      false,
      "applied",
    ),
    initial,
  );
});

test("studio image presentation exposes local busy operations", () => {
  const slot = { current: { id: "asset" } };
  assert.deepEqual(
    studioImagePresentation(slot, { kind: "applied" }, true),
    {
      label: "処理中",
      state: "busy",
    },
  );
  assert.deepEqual(studioImagePresentation(null, { kind: "idle" }, false), {
    label: "未設定",
    state: "idle",
  });
});

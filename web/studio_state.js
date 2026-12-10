export const EMPTY_STUDIO_STATE = Object.freeze({
  revision: -1,
  enabled: false,
  obs: {
    phase: "stopped",
    message: null,
    scene: null,
    ownedPid: null,
  },
  stream: {
    phase: "idle",
    elapsedMs: 0,
    kbps: null,
    droppedFrames: null,
    message: null,
  },
  image: {
    activeSlotId: null,
    slots: [],
    apply: { kind: "idle" },
  },
  config: {
    enabled: false,
    launchObs: true,
    hideObsWhenReady: true,
    sceneCollection: null,
    sceneName: null,
    retainImageVersions: 5,
    imageSlots: [],
  },
});

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

export function createStudioState(snapshot) {
  if (!snapshot || typeof snapshot !== "object") {
    return clone(EMPTY_STUDIO_STATE);
  }
  const base = clone(EMPTY_STUDIO_STATE);
  return {
    ...base,
    ...clone(snapshot),
    revision: Math.max(-1, Number(snapshot.revision) || 0),
    obs: { ...base.obs, ...(snapshot.obs ?? {}) },
    stream: { ...base.stream, ...(snapshot.stream ?? {}) },
    image: {
      ...base.image,
      ...(snapshot.image ?? {}),
      apply: snapshot.image?.apply ?? base.image.apply,
    },
    config: { ...base.config, ...(snapshot.config ?? {}) },
  };
}

export function reduceStudioEvent(current, event) {
  const snapshot = event?.snapshot ?? event;
  if (!snapshot || typeof snapshot !== "object") return current;
  const incomingRevision = Math.max(
    Number(event?.revision) || 0,
    Number(snapshot.revision) || 0,
  );
  if (incomingRevision <= (Number(current?.revision) || 0)) {
    return current;
  }
  return createStudioState({
    ...current,
    ...snapshot,
    revision: incomingRevision,
    obs: { ...(current?.obs ?? {}), ...(snapshot.obs ?? {}) },
    stream: { ...(current?.stream ?? {}), ...(snapshot.stream ?? {}) },
    image: {
      ...(current?.image ?? {}),
      ...(snapshot.image ?? {}),
      apply: snapshot.image?.apply ?? current?.image?.apply,
    },
    config: { ...(current?.config ?? {}), ...(snapshot.config ?? {}) },
  });
}

export function canApplyImage(studio) {
  const slotId = studio?.image?.activeSlotId;
  const apply = studio?.image?.apply;
  if (!studio?.enabled || !slotId) return false;
  if (!["idle", "applied", "failed", "uncertain"].includes(apply?.kind)) {
    return false;
  }
  return apply?.slotId !== slotId || apply?.kind !== "applying";
}

export function canRecoverObs(studio, recoveryBusy) {
  return Boolean(studio?.enabled) && !recoveryBusy;
}

export function isSupportedStudioImageFile(file) {
  const mediaType = String(file?.type ?? "").toLowerCase();
  if (mediaType === "image/png" || mediaType === "image/jpeg") return true;
  return /\.(?:png|jpe?g)$/i.test(String(file?.name ?? ""));
}

export function studioImagePresentation(slot, apply, actionBusy) {
  if (actionBusy) {
    return { label: "処理中", state: "busy" };
  }
  if (!slot) {
    return { label: "未設定", state: "idle" };
  }

  switch (apply?.kind) {
    case "importing":
      return { label: "取り込み中", state: "busy" };
    case "applying":
      return { label: "適用中", state: "busy" };
    case "failed":
      return { label: "失敗", state: "error" };
    case "uncertain":
      return { label: "要確認", state: "error" };
    case "applied":
      return { label: "適用済み", state: "applied" };
    default:
      return slot.current
        ? { label: "適用済み", state: "applied" }
        : { label: "未設定", state: "idle" };
  }
}

export function studioHistoryRenderKey(slot, actionBusy, applyKind) {
  return JSON.stringify({
    slotId: slot?.id ?? null,
    currentAssetId: slot?.currentAssetId ?? null,
    busy: actionBusy,
    applyKind: applyKind ?? "idle",
    history:
      slot?.history?.map((entry) => [
        entry.assetId,
        entry.originalName,
        entry.width,
        entry.height,
        entry.appliedAt,
      ]) ?? [],
  });
}

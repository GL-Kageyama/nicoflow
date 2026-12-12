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
  video: {
    phase: "disabled",
    capabilities: {
      supported: false,
      reasonCode: "VIDEO_NOT_PROBED",
      purpose: null,
      checkedConnectionEpoch: null,
    },
    purpose: null,
    selection: {
      baseScene: null,
      primary: null,
      cameraOverlay: null,
      microphone: null,
      cameraOverlayPreset: "bottom_right",
    },
    selectionRevision: 0,
    previewedRevision: null,
    disableRequested: false,
    composition: {
      prepared: false,
      baseScene: null,
      wrapperScene: null,
    },
    operation: { kind: "idle" },
    microphoneMuted: null,
    preview: { kind: "not_requested" },
    message: null,
  },
  config: {
    enabled: false,
    launchObs: true,
    hideObsWhenReady: true,
    sceneCollection: null,
    sceneName: null,
    retainImageVersions: 5,
    imageSlots: [],
    video: {
      enabled: false,
      disableRequested: false,
      consentVersion: null,
      consentedAt: null,
      purpose: null,
      baseScene: null,
      wrapperScene: null,
      primary: null,
      cameraOverlay: null,
      microphone: null,
      cameraOverlayPreset: "bottom_right",
    },
  },
});

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function ref(value, fields) {
  if (!value || typeof value !== "object") return null;
  const copy = {};
  for (const field of fields) {
    copy[field] = value[field] ?? null;
  }
  return copy;
}

function videoConfig(value, base) {
  const incoming = value && typeof value === "object" ? value : {};
  return {
    enabled: Boolean(incoming.enabled ?? base.enabled),
    disableRequested: Boolean(
      incoming.disableRequested ?? base.disableRequested,
    ),
    consentVersion: incoming.consentVersion ?? base.consentVersion,
    consentedAt: incoming.consentedAt ?? base.consentedAt,
    purpose: incoming.purpose ?? base.purpose,
    baseScene: ref(
      incoming.baseScene ?? base.baseScene,
      ["uuid", "name"],
    ),
    wrapperScene: ref(
      incoming.wrapperScene ?? base.wrapperScene,
      ["uuid", "name"],
    ),
    primary: ref(
      incoming.primary ?? base.primary,
      ["uuid", "name", "kind", "role", "ownership"],
    ),
    cameraOverlay: ref(
      incoming.cameraOverlay ?? base.cameraOverlay,
      ["uuid", "name", "kind", "role", "ownership"],
    ),
    microphone: ref(
      incoming.microphone ?? base.microphone,
      ["uuid", "name", "kind", "role", "ownership"],
    ),
    cameraOverlayPreset:
      incoming.cameraOverlayPreset ?? base.cameraOverlayPreset,
  };
}

function videoState(value, base = EMPTY_STUDIO_STATE.video) {
  const incoming = value && typeof value === "object" ? value : {};
  const capabilities =
    incoming.capabilities && typeof incoming.capabilities === "object"
      ? incoming.capabilities
      : {};
  const selection =
    incoming.selection && typeof incoming.selection === "object"
      ? incoming.selection
      : {};
  const composition =
    incoming.composition && typeof incoming.composition === "object"
      ? incoming.composition
      : {};
  const operation =
    incoming.operation && typeof incoming.operation === "object"
      ? incoming.operation
      : {};
  const preview =
    incoming.preview && typeof incoming.preview === "object"
      ? incoming.preview
      : {};
  return {
    phase: incoming.phase ?? base.phase,
    capabilities: {
      supported: Boolean(capabilities.supported ?? base.capabilities.supported),
      reasonCode: capabilities.reasonCode ?? base.capabilities.reasonCode,
      purpose: capabilities.purpose ?? base.capabilities.purpose,
      checkedConnectionEpoch:
        capabilities.checkedConnectionEpoch ??
        base.capabilities.checkedConnectionEpoch,
    },
    purpose: incoming.purpose ?? base.purpose,
    selection: {
      baseScene: ref(
        selection.baseScene ?? base.selection.baseScene,
        ["uuid", "name"],
      ),
      primary: ref(
        selection.primary ?? base.selection.primary,
        ["uuid", "name", "kind", "role", "ownership"],
      ),
      cameraOverlay: ref(
        selection.cameraOverlay ?? base.selection.cameraOverlay,
        ["uuid", "name", "kind", "role", "ownership"],
      ),
      microphone: ref(
        selection.microphone ?? base.selection.microphone,
        ["uuid", "name", "kind", "role", "ownership"],
      ),
      cameraOverlayPreset:
        selection.cameraOverlayPreset ?? base.selection.cameraOverlayPreset,
    },
    selectionRevision:
      incoming.selectionRevision ?? base.selectionRevision,
    previewedRevision:
      incoming.previewedRevision ?? base.previewedRevision,
    disableRequested: Boolean(
      incoming.disableRequested ?? base.disableRequested,
    ),
    composition: {
      prepared: Boolean(composition.prepared ?? base.composition.prepared),
      baseScene: ref(
        composition.baseScene ?? base.composition.baseScene,
        ["uuid", "name"],
      ),
      wrapperScene: ref(
        composition.wrapperScene ?? base.composition.wrapperScene,
        ["uuid", "name"],
      ),
    },
    operation: {
      kind: operation.kind ?? base.operation.kind,
      code: operation.code ?? base.operation.code ?? null,
      previousPreserved:
        operation.previousPreserved ??
        base.operation.previousPreserved ??
        null,
    },
    microphoneMuted: incoming.microphoneMuted ?? base.microphoneMuted,
    preview: {
      kind: preview.kind ?? base.preview.kind,
      revision: preview.revision ?? base.preview.revision ?? null,
      code: preview.code ?? base.preview.code ?? null,
    },
    message: incoming.message ?? base.message,
  };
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
    video: videoState(snapshot.video, base.video),
    config: {
      ...base.config,
      ...(snapshot.config ?? {}),
      video: videoConfig(snapshot.config?.video, base.config.video),
    },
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
    video: videoState(snapshot.video, current?.video ?? EMPTY_STUDIO_STATE.video),
    config: {
      ...(current?.config ?? {}),
      ...(snapshot.config ?? {}),
      video: videoConfig(
        snapshot.config?.video,
        current?.config?.video ?? EMPTY_STUDIO_STATE.config.video,
      ),
    },
  });
}

export function canApplyImage(studio) {
  const slotId = studio?.image?.activeSlotId;
  const apply = studio?.image?.apply;
  if (!studio?.enabled || !slotId) return false;
  if (["preparing", "disabling"].includes(studio?.video?.phase)) return false;
  if (!["idle", "applied", "failed", "uncertain"].includes(apply?.kind)) {
    return false;
  }
  return apply?.slotId !== slotId || apply?.kind !== "applying";
}

export function canRecoverObs(studio, recoveryBusy) {
  return Boolean(studio?.enabled) && !recoveryBusy;
}

export function videoPhaseLabel(phase) {
  return (
    {
      disabled: "未使用",
      unsupported: "この環境では利用できません",
      needs_consent: "同意が必要",
      needs_selection: "映像を選択してください",
      ready: "準備できます",
      needs_preview: "プレビュー更新待ち",
      preparing: "準備中",
      prepared: "準備済み",
      disabling: "復帰待ち",
      needs_attention: "OBS の確認が必要",
      failed: "準備失敗",
      uncertain: "状態確認が必要",
    }[phase] ?? "状態を確認中"
  );
}

export function videoSelectionLocked(studio) {
  if (["starting", "live", "stopping", "unknown"].includes(studio?.stream?.phase)) {
    return true;
  }
  return ["preparing", "disabling", "uncertain"].includes(studio?.video?.phase);
}

export function videoPreviewReady(studio) {
  const video = studio?.video;
  const revision = Number(video?.selectionRevision) || 0;
  return (
    video?.phase === "prepared" &&
    video?.preview?.kind === "fresh" &&
    Number(video?.previewedRevision) === revision &&
    !video?.disableRequested
  );
}

export function canPrepareVideo(studio) {
  if (videoSelectionLocked(studio)) return false;
  return ["ready", "needs_preview", "failed", "needs_attention"].includes(
    studio?.video?.phase,
  );
}

export function canStartVideoStream(studio) {
  if (!studio?.config?.video?.enabled) return true;
  return videoPreviewReady(studio);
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

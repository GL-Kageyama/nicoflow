import {
  EMPTY_STUDIO_STATE,
  canApplyImage,
  canPrepareVideo,
  canRecoverObs,
  canStartVideoStream,
  createStudioState,
  isSupportedStudioImageFile,
  reduceStudioEvent,
  studioHistoryRenderKey,
  studioImagePresentation,
  videoPhaseLabel,
  videoPreviewReady,
  videoSelectionLocked,
} from "./studio_state.js";

const DEFAULT_CONFIG = {
  version: 3,
  source: {
    kind: "innertube",
    url: "",
    lang: "ja",
    replayPath: null,
  },
  overlay: {
    durationMs: 6000,
    baseSizeRatio: 0.042,
    sizeScale: { small: 0.66, medium: 1, big: 1.6 },
    lineGap: 0.18,
    opacity: 1,
    strokeWidth: 0.05,
    showAuthor: "none",
    laneAlign: "top",
    maxOnScreen: 120,
    spawnPerSecond: 12,
    backlogMax: 50,
    overflowPolicy: "dropOldest",
    autoShrinkLong: true,
    topMarginRatio: 0,
    bottomMarginRatio: 0,
    palette: "white",
    customColor: "#ffffff",
    fontFamily: "M PLUS 1p",
    fontWeight: 700,
    letterSpacing: 0,
  },
  superchat: { mode: "pin", maxPinMs: 60000, maxPins: 3 },
  membership: { show: false },
  commands: {
    enabled: false,
    prefix: "/",
    allow: [
      "big",
      "small",
      "ue",
      "shita",
      "naka",
      "red",
      "blue",
      "green",
      "yellow",
      "purple",
      "cyan",
      "white",
      "black",
      "@",
    ],
  },
  filter: {
    ngWords: [],
    ngUsers: [],
    maxLength: 200,
    sameUserCooldownMs: 0,
    dropSystemMessages: true,
  },
  server: { port: 8787 },
  obs: { autoSetup: true, sourceName: "NicoFlow" },
  studio: {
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
  app: { launchAtLogin: false, autoConnect: true, logComments: false },
};

const DEFAULT_STATS = {
  received: 0,
  filtered: 0,
  sent: 0,
  droppedChannel: 0,
  clients: 0,
  queueHint: 0,
  obsClientsOnScreen: 0,
  displayDelayMs: 0,
};

const core = window.__TAURI__?.core;
const tauriEvents = window.__TAURI__?.event;
const isTauri = Boolean(core?.invoke);
const fallback = {
  config: clone(DEFAULT_CONFIG),
  status: { state: "idle" },
  paused: false,
  stats: clone(DEFAULT_STATS),
  lastUrl: "",
  warnings: [],
  previewUrl: "../overlay/index.html?preview=1&demo=1",
  studio: structuredClone(EMPTY_STUDIO_STATE),
};

const elements = {
  connectionPill: document.querySelector("#connection-pill"),
  connectionText: document.querySelector("#connection-text"),
  sourceUrl: document.querySelector("#source-url"),
  connectButton: document.querySelector("#connect-button"),
  disconnectButton: document.querySelector("#disconnect-button"),
  mockDemoButton: document.querySelector("#mock-demo-button"),
  warningBanner: document.querySelector("#warning-banner"),
  preview: document.querySelector("#overlay-preview"),
  previewEmpty: document.querySelector("#preview-empty"),
  pauseButton: document.querySelector("#pause-button"),
  testButton: document.querySelector("#test-button"),
  testForm: document.querySelector("#test-form"),
  testText: document.querySelector("#test-text"),
  clearButton: document.querySelector("#clear-button"),
  duration: document.querySelector("#duration"),
  durationValue: document.querySelector("#duration-value"),
  size: document.querySelector("#size"),
  sizeValue: document.querySelector("#size-value"),
  density: document.querySelector("#density"),
  densityValue: document.querySelector("#density-value"),
  opacity: document.querySelector("#opacity"),
  opacityValue: document.querySelector("#opacity-value"),
  fontFamily: document.querySelector("#font-family"),
  showAuthor: document.querySelector("#show-author"),
  stroke: document.querySelector("#stroke"),
  strokeValue: document.querySelector("#stroke-value"),
  laneAlign: document.querySelector("#lane-align"),
  palette: document.querySelector("#palette"),
  customColor: document.querySelector("#custom-color"),
  customColorValue: document.querySelector("#custom-color-value"),
  superchatMode: document.querySelector("#superchat-mode"),
  membershipShow: document.querySelector("#membership-show"),
  commandsEnabled: document.querySelector("#commands-enabled"),
  cooldown: document.querySelector("#cooldown"),
  cooldownValue: document.querySelector("#cooldown-value"),
  ngWords: document.querySelector("#ng-words"),
  ngUsers: document.querySelector("#ng-users"),
  ngCount: document.querySelector("#ng-count"),
  saveNgButton: document.querySelector("#save-ng-button"),
  diagnosticsPanel: document.querySelector("#diagnostics-panel"),
  diagnosticsSummary: document.querySelector("#diagnostics-summary"),
  diagnosticsMessage: document.querySelector("#diagnostics-message"),
  diagnosticsList: document.querySelector("#diagnostics-list"),
  runDiagnosticsButton: document.querySelector("#run-diagnostics-button"),
  openLogsButton: document.querySelector("#open-logs-button"),
  obsMessage: document.querySelector("#obs-message"),
  obsSetupButton: document.querySelector("#obs-setup-button"),
  copyUrlButton: document.querySelector("#copy-url-button"),
  updateDialog: document.querySelector("#update-dialog"),
  updateCurrentVersion: document.querySelector("#update-current-version"),
  updateVersion: document.querySelector("#update-version"),
  updateNotes: document.querySelector("#update-notes"),
  updateLaterButton: document.querySelector("#update-later-button"),
  updateInstallButton: document.querySelector("#update-install-button"),
  saveState: document.querySelector("#save-state"),
  toast: document.querySelector("#toast"),
  metricReceived: document.querySelector("#metric-received"),
  metricSent: document.querySelector("#metric-sent"),
  metricFiltered: document.querySelector("#metric-filtered"),
  metricDropped: document.querySelector("#metric-dropped"),
  metricOnScreen: document.querySelector("#metric-on-screen"),
  metricQueue: document.querySelector("#metric-queue"),
  metricLatency: document.querySelector("#metric-latency"),
  studioEnabled: document.querySelector("#studio-enabled"),
  studioSummary: document.querySelector("#studio-summary"),
  studioDisabledNote: document.querySelector("#studio-disabled-note"),
  studioBody: document.querySelector("#studio-body"),
  studioObsState: document.querySelector("#studio-obs-state"),
  studioObsDetail: document.querySelector("#studio-obs-detail"),
  studioStreamState: document.querySelector("#studio-stream-state"),
  studioStreamDetail: document.querySelector("#studio-stream-detail"),
  studioImageState: document.querySelector("#studio-image-state"),
  studioImageDetail: document.querySelector("#studio-image-detail"),
  studioPrepareButton: document.querySelector("#studio-prepare-button"),
  studioStartButton: document.querySelector("#studio-start-button"),
  studioStopButton: document.querySelector("#studio-stop-button"),
  studioShowButton: document.querySelector("#studio-show-button"),
  studioWarning: document.querySelector("#studio-warning"),
  studioVideoEnabled: document.querySelector("#studio-video-enabled"),
  studioVideoSummary: document.querySelector("#studio-video-summary"),
  studioVideoConsent: document.querySelector("#studio-video-consent"),
  studioVideoConsentCheckbox: document.querySelector("#studio-video-consent-checkbox"),
  studioVideoConsentButton: document.querySelector("#studio-video-consent-button"),
  studioVideoSetup: document.querySelector("#studio-video-setup"),
  studioVideoPhase: document.querySelector("#studio-video-phase"),
  studioVideoDetail: document.querySelector("#studio-video-detail"),
  studioVideoPurpose: document.querySelector("#studio-video-purpose"),
  studioVideoBaseScene: document.querySelector("#studio-video-base-scene"),
  studioVideoRefreshScenes: document.querySelector("#studio-video-refresh-scenes"),
  studioVideoApplyPurpose: document.querySelector("#studio-video-apply-purpose"),
  studioVideoPrimary: document.querySelector("#studio-video-primary"),
  studioVideoRefreshPrimary: document.querySelector("#studio-video-refresh-primary"),
  studioVideoUsePrimary: document.querySelector("#studio-video-use-primary"),
  studioVideoConfirmObsTarget: document.querySelector("#studio-video-confirm-obs-target"),
  studioVideoOverlayRole: document.querySelector("#studio-video-overlay-role"),
  studioVideoOverlay: document.querySelector("#studio-video-overlay"),
  studioVideoRefreshOverlay: document.querySelector("#studio-video-refresh-overlay"),
  studioVideoUseOverlay: document.querySelector("#studio-video-use-overlay"),
  studioVideoClearOverlay: document.querySelector("#studio-video-clear-overlay"),
  studioVideoPreset: document.querySelector("#studio-video-preset"),
  studioVideoMicrophone: document.querySelector("#studio-video-microphone"),
  studioVideoRefreshMicrophone: document.querySelector("#studio-video-refresh-microphone"),
  studioVideoUseMicrophone: document.querySelector("#studio-video-use-microphone"),
  studioVideoClearMicrophone: document.querySelector("#studio-video-clear-microphone"),
  studioVideoMuted: document.querySelector("#studio-video-muted"),
  studioVideoMigration: document.querySelector("#studio-video-migration"),
  studioVideoPrepareButton: document.querySelector("#studio-video-prepare"),
  studioVideoPreviewButton: document.querySelector("#studio-video-preview"),
  studioVideoPreview: document.querySelector("#studio-video-preview-image"),
  studioVideoPreviewPlaceholder: document.querySelector("#studio-video-preview-placeholder"),
  studioSlotSelect: document.querySelector("#studio-slot-select"),
  studioAddSlotButton: document.querySelector("#studio-add-slot-button"),
  studioDropzone: document.querySelector("#studio-dropzone"),
  studioImagePreview: document.querySelector("#studio-image-preview"),
  studioImagePlaceholder: document.querySelector("#studio-image-placeholder"),
  studioFileInput: document.querySelector("#studio-file-input"),
  studioImageName: document.querySelector("#studio-image-name"),
  studioImageDimensions: document.querySelector("#studio-image-dimensions"),
  studioFit: document.querySelector("#studio-fit"),
  studioHistoryList: document.querySelector("#studio-history-list"),
  studioSlotDialog: document.querySelector("#studio-slot-dialog"),
  studioSlotForm: document.querySelector("#studio-slot-form"),
  studioSlotMode: document.querySelector("#studio-slot-mode"),
  studioSlotLabel: document.querySelector("#studio-slot-label"),
  studioBindFields: document.querySelector("#studio-bind-fields"),
  studioSlotSource: document.querySelector("#studio-slot-source"),
  studioSlotScene: document.querySelector("#studio-slot-scene"),
  studioSlotConfirm: document.querySelector("#studio-slot-confirm"),
  studioSlotCancel: document.querySelector("#studio-slot-cancel"),
};

let config = clone(DEFAULT_CONFIG);
let paused = false;
let pendingPatch = {};
let patchTimer = 0;
let patchRevision = 0;
let toastTimer = 0;
let statusTimer = 0;
let studio = structuredClone(EMPTY_STUDIO_STATE);
let studioImageCache = new Map();
let lastStudioHistoryRenderKey = "";
let studioTimer = 0;
let studioActionBusy = false;
let studioVideoPurposeDirty = false;
let studioRecoveryBusy = false;
let studioVideoCatalogs = {
  baseScenes: [],
  primary: [],
  overlay: [],
  microphone: [],
};
let studioVideoPreviewUrl = "";
let studioVideoPreviewRevision = null;
const studioVideoCatalogLoading = new Set();

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function isObject(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function mergeDeep(base, patch) {
  const result = clone(base);
  for (const [key, value] of Object.entries(patch ?? {})) {
    if (isObject(value) && isObject(result[key])) {
      result[key] = mergeDeep(result[key], value);
    } else {
      result[key] = clone(value);
    }
  }
  return result;
}

function fallbackSnapshot() {
  return {
    config: clone(fallback.config),
    status: clone(fallback.status),
    obs: {
      state: "manual",
      sourceName: fallback.config.obs.sourceName,
      message:
        "OBS 自動設定はデスクトップアプリで利用できます。OBS 用 URL をコピーしてください。",
    },
    lastUrl: fallback.lastUrl,
    paused: fallback.paused,
    previewUrl: fallback.previewUrl,
    warnings: clone(fallback.warnings),
    studio: clone(fallback.studio),
  };
}

async function invoke(command, args = {}) {
  if (isTauri) {
    return core.invoke(command, args);
  }

  switch (command) {
    case "get_snapshot":
      return fallbackSnapshot();
    case "get_status":
      return {
        status: clone(fallback.status),
        stats: clone(fallback.stats),
        paused: fallback.paused,
      };
    case "set_config": {
      fallback.config = mergeDeep(fallback.config, args.patch ?? {});
      return clone(fallback.config);
    }
    case "connect":
      fallback.status = { state: "live", since: Date.now() };
      fallback.stats.received = 60;
      fallback.stats.sent = 60;
      return null;
    case "disconnect":
      fallback.status = { state: "idle" };
      return null;
    case "send_test":
      fallback.stats.received += 1;
      fallback.stats.sent += 1;
      return null;
    case "clear":
      return null;
    case "set_paused":
      fallback.paused = Boolean(args.paused);
      return null;
    case "obs_manual_url":
      return "../overlay/index.html";
    case "get_update_notice":
      return null;
    case "obs_setup":
      throw new Error(
        "OBS 自動設定はデスクトップアプリで利用できます。OBS 用 URL をコピーしてください。",
      );
    case "studio_get_snapshot":
      return clone(studio);
    case "studio_prepare":
      return fallbackStudioPrepare();
    case "studio_show_obs":
      return null;
    case "studio_start_stream":
      return fallbackStudioStream("live");
    case "studio_stop_stream":
      return fallbackStudioStream("idle");
    case "studio_video_accept_terms":
      return fallbackStudioVideoAccept(args.consentVersion);
    case "studio_video_enable":
      return fallbackStudioVideoEnable(args.enabled);
    case "studio_video_list_base_scenes":
      return [
        {
          selectionId: "fallback-scene-nicoflow",
          label: "NicoFlow",
          isCurrentProgramScene: true,
        },
        {
          selectionId: "fallback-scene-alt",
          label: "予備シーン",
          isCurrentProgramScene: false,
        },
      ];
    case "studio_video_set_purpose":
      return fallbackStudioVideoSetPurpose(args);
    case "studio_video_list_targets":
      return fallbackStudioVideoTargets(args.role);
    case "studio_video_select_target":
      return fallbackStudioVideoSelect(args);
    case "studio_video_confirm_obs_target":
      return fallbackStudioVideoSelect({
        role: "primary",
        selectionId: "fallback-confirmed-display",
      });
    case "studio_video_clear_role":
      return fallbackStudioVideoClear(args.role);
    case "studio_video_set_overlay_preset":
      return fallbackStudioVideoPreset(args.preset);
    case "studio_video_prepare":
      return fallbackStudioVideoPrepare();
    case "studio_video_preview":
      return {
        dataUrl: fallbackVideoDataUrl(),
        capturedAt: new Date().toISOString(),
      };
    case "studio_video_set_microphone_muted":
      return fallbackStudioVideoMute(args.muted);
    case "studio_create_managed_slot":
      return fallbackStudioCreateSlot(args.label, args.fit);
    case "studio_bind_image_source":
      return fallbackStudioBindSlot(args);
    case "studio_import_image":
      return fallbackStudioImport(args);
    case "studio_apply_image":
      return fallbackStudioApply(args);
    case "studio_restore_image":
      return fallbackStudioApply(args);
    case "studio_set_image_fit":
      return fallbackStudioSetFit(args.slotId, args.fit);
    case "studio_image_data_url":
      return fallbackStudioImageUrl(args.assetId);
    case "run_diagnostics":
      return fallbackDiagnostics();
    case "open_logs":
      showToast("ログフォルダはデスクトップアプリで開けます");
      return null;
    default:
      throw new Error(`${command} は現在の段階では利用できません`);
  }
}

function fallbackDiagnostics() {
  return [
    {
      id: "internet",
      label: "インターネット接続",
      ok: false,
      message: "アプリ内で実行してください。",
      action: null,
    },
    {
      id: "youtubePage",
      label: "YouTube ページ取得",
      ok: false,
      message: "配信 URL を設定してください。",
      action: { id: "focus-url", label: "URL を入力" },
    },
    {
      id: "continuation",
      label: "チャット継続トークン抽出",
      ok: false,
      message: "ページ取得後に確認します。",
      action: null,
    },
    {
      id: "poll",
      label: "ポーリング 1 回",
      ok: false,
      message: "継続トークン取得後に確認します。",
      action: null,
    },
    {
      id: "font",
      label: "フォント読み込み",
      ok: false,
      message: "WebView 側で確認します。",
      action: { id: "focus-font", label: "フォント設定" },
    },
    {
      id: "obs",
      label: "OBS 接続 / シーン取得",
      ok: false,
      message: "OBS を起動し、websocket の設定を確認してください。",
      action: { id: "obs-setup", label: "OBS に追加" },
    },
    {
      id: "port",
      label: "ローカルサーバ待受",
      ok: false,
      message: "アプリ内で実行してください。",
      action: null,
    },
  ];
}

const fallbackStudioAssets = new Map();

function bumpStudio(update) {
  const next = clone(studio);
  update(next);
  next.revision = (Number(next.revision) || 0) + 1;
  studio = createStudioState(next);
  return clone(studio);
}

function fallbackStudioPrepare() {
  return bumpStudio((next) => {
    next.enabled = true;
    next.obs = {
      phase: "ready",
      message: null,
      scene: "NicoFlow",
      ownedPid: 4242,
    };
    next.stream = {
      phase: "idle",
      elapsedMs: 0,
      kbps: null,
      droppedFrames: 0,
      message: null,
    };
  });
}

function fallbackStudioVideoAccept(consentVersion) {
  return bumpStudio((next) => {
    next.config.video.consentVersion = consentVersion;
    next.config.video.consentedAt = new Date().toISOString();
    next.video.phase = "needs_selection";
    next.video.message = "配信方法と映像を選択してください。";
  });
}

function fallbackStudioVideoEnable(enabled) {
  return bumpStudio((next) => {
    next.config.video.enabled = Boolean(enabled);
    next.config.video.disableRequested = false;
    next.video.phase = enabled ? "needs_selection" : "disabled";
    next.video.message = enabled ? "配信方法と映像を選択してください。" : null;
  });
}

function fallbackStudioVideoSetPurpose(args) {
  return bumpStudio((next) => {
    next.config.video.purpose = args.purpose;
    next.config.video.baseScene = {
      uuid: args.baseSceneSelectionId,
      name:
        studioVideoCatalogs.baseScenes.find(
          (scene) => scene.selectionId === args.baseSceneSelectionId,
        )?.label ?? "NicoFlow",
    };
    next.video.phase = "needs_selection";
    next.video.purpose = args.purpose;
    next.video.selection.baseScene = next.config.video.baseScene;
    next.video.selectionRevision += 1;
    next.video.previewedRevision = null;
    next.video.preview = { kind: "not_requested" };
  });
}

function fallbackStudioVideoTargets(role) {
  if (role === "primary") {
    return [
      { selectionId: "fallback-camera", label: "FaceTime HD Camera", available: true },
    ];
  }
  if (role === "camera_overlay") {
    return [
      { selectionId: "fallback-overlay-camera", label: "FaceTime HD Camera", available: true },
    ];
  }
  return [
    { selectionId: "fallback-microphone", label: "MacBook Microphone", available: true },
  ];
}

function fallbackVideoRef(role, selectionId) {
  const kind =
    role === "microphone"
      ? "microphone"
      : role === "camera_overlay"
        ? "camera"
        : "camera";
  return {
    uuid: selectionId,
    name: `NicoFlow ${role}`,
    kind,
    role,
    ownership: "managed",
  };
}

function fallbackStudioVideoSelect(args) {
  return bumpStudio((next) => {
    if (args.role === "primary") {
      next.config.video.primary = fallbackVideoRef(args.role, args.selectionId);
      next.video.selection.primary = next.config.video.primary;
    } else if (args.role === "camera_overlay") {
      next.config.video.cameraOverlay = fallbackVideoRef(args.role, args.selectionId);
      next.video.selection.cameraOverlay = next.config.video.cameraOverlay;
    } else {
      next.config.video.microphone = fallbackVideoRef(args.role, args.selectionId);
      next.video.selection.microphone = next.config.video.microphone;
    }
    next.video.selectionRevision += 1;
    next.video.previewedRevision = null;
    next.video.phase =
      next.config.video.baseScene && next.config.video.primary
        ? "ready"
        : "needs_selection";
  });
}

function fallbackStudioVideoClear(role) {
  return bumpStudio((next) => {
    if (role === "primary") {
      next.config.video.primary = null;
      next.video.selection.primary = null;
    } else if (role === "camera_overlay") {
      next.config.video.cameraOverlay = null;
      next.video.selection.cameraOverlay = null;
    } else {
      next.config.video.microphone = null;
      next.video.selection.microphone = null;
    }
    next.video.selectionRevision += 1;
    next.video.phase = "needs_selection";
  });
}

function fallbackStudioVideoPreset(preset) {
  return bumpStudio((next) => {
    next.config.video.cameraOverlayPreset = preset;
    next.video.selection.cameraOverlayPreset = preset;
    next.video.selectionRevision += 1;
  });
}

function fallbackStudioVideoPrepare() {
  const snapshot = bumpStudio((next) => {
    next.video.phase = "prepared";
    next.video.previewedRevision = next.video.selectionRevision;
    next.video.preview = {
      kind: "fresh",
      revision: next.video.selectionRevision,
    };
    next.video.composition = {
      prepared: true,
      baseScene: next.video.selection.baseScene,
      wrapperScene: { uuid: "fallback-wrapper", name: "NicoFlow Studio - DEMO" },
    };
    next.video.operation = { kind: "applied" };
    next.video.message = "配信の準備ができました。";
  });
  return {
    snapshot: snapshot.video,
    preview: {
      dataUrl: fallbackVideoDataUrl(),
      capturedAt: new Date().toISOString(),
    },
  };
}

function fallbackStudioVideoMute(muted) {
  return bumpStudio((next) => {
    next.video.microphoneMuted = Boolean(muted);
  });
}

function fallbackVideoDataUrl() {
  return "data:image/svg+xml;charset=utf-8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='640' height='360'%3E%3Crect width='640' height='360' fill='%23252a35'/%3E%3Ctext x='320' y='188' text-anchor='middle' fill='%23f4f7fb' font-size='24'%3ENicoFlow Preview%3C/text%3E%3C/svg%3E";
}

function fallbackStudioCreateSlot(label, fit = "contain") {
  const slotId = `slot-${Date.now()}`;
  return bumpStudio((next) => {
    const slot = {
      id: slotId,
      label,
      sourceName: `NicoFlow Image - ${label}`,
      sceneName: next.obs.scene ?? "NicoFlow",
      fit,
      currentAssetId: null,
      current: null,
      history: [],
      available: true,
      message: null,
    };
    next.image.slots.push(slot);
    next.image.activeSlotId = slotId;
  });
}

function fallbackStudioBindSlot(args) {
  return bumpStudio((next) => {
    let slot = next.image.slots.find((item) => item.id === args.slotId);
    if (!slot) {
      slot = {
        id: args.slotId,
        label: args.sourceName,
        sourceName: args.sourceName,
        sceneName: args.sceneName ?? next.obs.scene ?? "NicoFlow",
        fit: "contain",
        currentAssetId: null,
        current: null,
        history: [],
        available: true,
        message: null,
      };
      next.image.slots.push(slot);
    }
    slot.sourceName = args.sourceName;
    slot.sceneName = args.sceneName ?? slot.sceneName;
    slot.available = true;
    next.image.activeSlotId = slot.id;
  });
}

async function fallbackStudioImport(args) {
  const bytes = Uint8Array.from(args.bytes ?? []);
  const blob = new Blob([bytes], { type: imageMediaType(args.originalName) });
  const url = URL.createObjectURL(blob);
  const dimensions = await imageDimensions(url);
  const id = `asset-${Date.now()}`;
  const slot = studio.image.slots.find((item) => item.id === args.slotId);
  const asset = {
    id,
    slotId: args.slotId,
    sha256: "demo",
    path: "",
    mediaType: blob.type,
    width: dimensions.width,
    height: dimensions.height,
    byteSize: bytes.length,
    originalName: args.originalName,
    importedAt: new Date().toISOString(),
    thumbnailPath: null,
    _previewUrl: url,
  };
  fallbackStudioAssets.set(id, asset);
  const entry = {
    assetId: id,
    sha256: "demo",
    relativePath: "",
    width: asset.width,
    height: asset.height,
    byteSize: asset.byteSize,
    originalName: args.originalName,
    importedAt: asset.importedAt,
    appliedAt: null,
    thumbnailPath: null,
  };
  bumpStudio((next) => {
    const target = next.image.slots.find((item) => item.id === slot?.id);
    if (target) target.history.unshift(entry);
    next.image.apply = { kind: "idle" };
  });
  return { asset: clone(asset), reused: false, warning: null };
}

function fallbackStudioApply(args) {
  const asset = fallbackStudioAssets.get(args.assetId);
  return bumpStudio((next) => {
    const slot = next.image.slots.find((item) => item.id === args.slotId);
    if (!slot || !asset) throw new Error("画像スロットが見つかりません");
    slot.currentAssetId = asset.id;
    slot.current = clone(asset);
    slot.available = true;
    const entry = slot.history.find((item) => item.assetId === asset.id);
    if (entry) entry.appliedAt = new Date().toISOString();
    next.image.apply = {
      kind: "applied",
      slotId: args.slotId,
      assetId: args.assetId,
      operationId: `demo-${Date.now()}`,
    };
  });
  return Promise.resolve({
    operationId: `demo-${Date.now()}`,
    slotId: args.slotId,
    assetId: args.assetId,
    alreadyApplied: false,
    message: "画像を適用しました。",
  });
}

function fallbackStudioSetFit(slotId, fit) {
  return bumpStudio((next) => {
    const slot = next.image.slots.find((item) => item.id === slotId);
    if (slot) slot.fit = fit;
  });
}

function fallbackStudioStream(phase) {
  return bumpStudio((next) => {
    next.stream.phase = phase;
    next.stream.elapsedMs = phase === "live" ? 1000 : 0;
    next.stream.kbps = phase === "live" ? 6000 : null;
  });
}

function fallbackStudioImageUrl(assetId) {
  return fallbackStudioAssets.get(assetId)?._previewUrl ?? "";
}

function imageMediaType(name) {
  return /\.jpe?g$/i.test(name) ? "image/jpeg" : "image/png";
}

function imageDimensions(url) {
  return new Promise((resolve) => {
    const image = new Image();
    image.onload = () =>
      resolve({ width: image.naturalWidth || 1920, height: image.naturalHeight || 1080 });
    image.onerror = () => resolve({ width: 1920, height: 1080 });
    image.src = url;
  });
}

function showToast(message, isError = false) {
  window.clearTimeout(toastTimer);
  elements.toast.textContent = message;
  elements.toast.style.background = isError ? "#9d3024" : "#26323c";
  elements.toast.hidden = false;
  toastTimer = window.setTimeout(() => {
    elements.toast.hidden = true;
  }, 3600);
}

function showUpdateNotice(notice) {
  if (!notice?.version || !elements.updateDialog) return;
  elements.updateCurrentVersion.textContent = notice.currentVersion || "-";
  elements.updateVersion.textContent = notice.version;
  if (notice.notes) {
    elements.updateNotes.textContent = notice.notes;
    elements.updateNotes.hidden = false;
  } else {
    elements.updateNotes.textContent = "";
    elements.updateNotes.hidden = true;
  }
  elements.updateInstallButton.disabled = false;
  elements.updateInstallButton.textContent = "更新する";
  if (!elements.updateDialog.open) {
    elements.updateDialog.showModal();
  }
}

async function installAvailableUpdate() {
  elements.updateInstallButton.disabled = true;
  elements.updateInstallButton.textContent = "更新中";
  try {
    await invoke("install_update");
    elements.updateDialog.close();
    showToast("更新を適用しました");
  } catch (error) {
    showToast(errorText(error), true);
    elements.updateInstallButton.disabled = false;
    elements.updateInstallButton.textContent = "更新する";
  }
}

function errorText(error) {
  if (typeof error === "string") return error;
  if (Array.isArray(error)) {
    return error
      .map((item) => `${item.path ?? "設定"}: ${item.message ?? item}`)
      .join("\n");
  }
  if (error?.safeMessage) return error.safeMessage;
  if (error?.message) return error.message;
  if (error?.error) return error.error;
  try {
    return JSON.stringify(error);
  } catch {
    return "処理に失敗しました";
  }
}

function errorCode(error) {
  if (typeof error === "string") return error;
  return error?.code ?? error?.error?.code ?? null;
}

function formatNumber(value) {
  return new Intl.NumberFormat("ja-JP").format(Number(value) || 0);
}

function updateRangeLabels() {
  const overlay = config.overlay;
  elements.durationValue.textContent = `${(overlay.durationMs / 1000).toFixed(1)} 秒`;
  elements.sizeValue.textContent = `${Number(overlay.sizeScale.medium).toFixed(2)}×`;
  elements.densityValue.textContent = `${Math.round(overlay.spawnPerSecond)} 件/秒`;
  elements.opacityValue.textContent = `${Math.round(overlay.opacity * 100)}%`;
  elements.strokeValue.textContent = `${Math.round(overlay.strokeWidth * 100)}%`;
  elements.cooldownValue.textContent = `${Math.round(
    config.filter.sameUserCooldownMs / 1000,
  )} 秒`;
  elements.customColorValue.textContent = overlay.customColor;
  elements.customColor.disabled = overlay.palette !== "custom";
}

function setControlValues(next) {
  config = clone(next);
  const overlay = config.overlay;
  elements.sourceUrl.value = config.source.url ?? "";
  elements.duration.value = String(overlay.durationMs);
  elements.size.value = String(overlay.sizeScale.medium);
  elements.density.value = String(overlay.spawnPerSecond);
  elements.opacity.value = String(Math.round(overlay.opacity * 100));
  elements.fontFamily.value = normalizeFont(overlay.fontFamily);
  elements.showAuthor.value = overlay.showAuthor;
  elements.stroke.value = String(overlay.strokeWidth);
  elements.laneAlign.value = overlay.laneAlign;
  elements.palette.value = overlay.palette;
  elements.customColor.value = /^#[0-9a-f]{6}$/i.test(overlay.customColor)
    ? overlay.customColor
    : "#ffffff";
  elements.superchatMode.value = config.superchat.mode;
  elements.membershipShow.checked = Boolean(config.membership.show);
  elements.commandsEnabled.checked = Boolean(config.commands.enabled);
  elements.cooldown.value = String(config.filter.sameUserCooldownMs);
  elements.ngWords.value = config.filter.ngWords.join("\n");
  elements.ngUsers.value = config.filter.ngUsers.join("\n");
  elements.ngCount.textContent = `${
    config.filter.ngWords.length + config.filter.ngUsers.length
  } 件`;
  elements.customColor.disabled = overlay.palette !== "custom";
  elements.saveNgButton.disabled = false;
  updateRangeLabels();
}

function normalizeFont(fontFamily) {
  const value = String(fontFamily ?? "").replace(/^"|"$/g, "");
  const options = [...elements.fontFamily.options].map((option) => option.value);
  return options.includes(value) ? value : "M PLUS 1p";
}

function statusPresentation(status) {
  const state = status?.state ?? "idle";
  switch (state) {
    case "live":
      return { state: "live", text: "コメント受信中" };
    case "resolving":
      return { state: "busy", text: "配信を確認中" };
    case "waitingForStart":
      return { state: "busy", text: "配信開始待ち" };
    case "connecting":
      return { state: "busy", text: "接続中" };
    case "reconnecting":
      return {
        state: "busy",
        text: `再接続中 ${status.attempt ?? ""}`.trim(),
      };
    case "ended":
      return { state: "idle", text: "配信終了" };
    case "error":
      return { state: "error", text: status.message || "エラー" };
    default:
      return { state: "idle", text: "待機中" };
  }
}

function renderStatus(status) {
  const presentation = statusPresentation(status);
  elements.connectionPill.dataset.state = presentation.state;
  elements.connectionText.textContent = presentation.text;
  elements.connectionPill.title =
    status?.hint || (status?.message ?? presentation.text);
}

function formatDelay(value) {
  const milliseconds = Math.max(0, Number(value) || 0);
  if (milliseconds < 1000) return `${Math.round(milliseconds)} ms`;
  return `${(milliseconds / 1000).toFixed(1)} 秒`;
}

function renderStats(stats, client = {}) {
  const value = stats ?? DEFAULT_STATS;
  elements.metricReceived.textContent = formatNumber(value.received);
  elements.metricSent.textContent = formatNumber(value.sent);
  elements.metricFiltered.textContent = formatNumber(value.filtered);
  elements.metricDropped.textContent = formatNumber(
    (value.droppedChannel ?? 0) +
      (client.droppedLocal ?? value.droppedLocal ?? 0),
  );
  elements.metricOnScreen.textContent = formatNumber(value.obsClientsOnScreen);
  elements.metricQueue.textContent = formatNumber(value.queueHint);
  elements.metricLatency.textContent = formatDelay(
    client.displayDelayMs ?? value.displayDelayMs,
  );
}

function renderObs(obs) {
  const state = obs?.state ?? "disconnected";
  const sourceName = obs?.sourceName ?? config.obs.sourceName;
  const fallbackMessages = {
    disconnected: "OBS の自動設定を開始できます。",
    busy: "OBS のシーンを確認しています。",
    ready: `ソース: ${sourceName}`,
    manual: "OBS に自動で追加できませんでした。OBS 用 URL をコピーしてください。",
  };
  elements.obsMessage.textContent =
    obs?.message ||
    fallbackMessages[state] ||
    "OBS の接続状態を確認しています。";
  elements.obsSetupButton.disabled = state === "busy";
  elements.obsSetupButton.textContent =
    state === "ready"
      ? "再設定"
      : state === "manual"
        ? "もう一度試す"
        : "OBS に追加";
}

function setStudioSnapshot(snapshot) {
  studio = reduceStudioEvent(studio, snapshot);
  if (studio.config) {
    config.studio = clone(studio.config);
  }
  renderStudio();
}

function renderStudio() {
  const enabled = Boolean(studio.enabled);
  elements.studioEnabled.checked = enabled;
  elements.studioDisabledNote.hidden = enabled;
  elements.studioBody.hidden = !enabled;
  elements.studioSummary.textContent = enabled
    ? studioSummaryText()
    : "OBS Hidden Studio は無効です。";

  const obsPhase = studio.obs?.phase ?? "stopped";
  elements.studioObsState.textContent = obsPhaseLabel(obsPhase);
  elements.studioObsDetail.textContent = studio.obs?.scene
    ? `シーン: ${studio.obs.scene}`
    : studio.obs?.ownedPid
      ? `所有 PID: ${studio.obs.ownedPid}`
      : "シーン: -";
  elements.studioObsState.parentElement.dataset.state =
    obsPhase === "ready"
      ? "ready"
      : obsPhase === "needs_attention" || obsPhase === "incompatible"
        ? "error"
        : obsPhase === "launching" || obsPhase === "connecting" || obsPhase === "reconnecting"
          ? "busy"
          : "idle";

  const streamPhase = studio.stream?.phase ?? "idle";
  elements.studioStreamState.textContent = streamPhaseLabel(streamPhase);
  elements.studioStreamDetail.textContent = `${formatElapsed(
    studio.stream?.elapsedMs,
  )} / ${studio.stream?.kbps ? `${formatNumber(studio.stream.kbps)} kbps` : "- kbps"} / drop ${
    formatNumber(studio.stream?.droppedFrames)
  }`;
  elements.studioStreamState.parentElement.dataset.state =
    streamPhase === "live"
      ? "live"
      : streamPhase === "error" || streamPhase === "unknown"
        ? "error"
        : streamPhase === "starting" || streamPhase === "stopping"
          ? "busy"
          : "idle";

  const slots = studio.image?.slots ?? [];
  if (!slots.some((slot) => slot.id === studio.image.activeSlotId)) {
    studio.image.activeSlotId = slots[0]?.id ?? null;
  }
  const active = activeStudioSlot();
  elements.studioSlotSelect.replaceChildren(
    optionNode("", slots.length ? "スロットを選択" : "スロットなし"),
    ...slots.map((slot) => optionNode(slot.id, slot.label || slot.sourceName)),
  );
  elements.studioSlotSelect.value = active?.id ?? "";
  elements.studioFit.value = active?.fit ?? "contain";

  renderStudioImage(active);
  renderStudioHistory(active);
  renderStudioVideo();

  const apply = studio.image?.apply ?? { kind: "idle" };
  const imageInputAvailable = canApplyImage(studio) && !studioActionBusy;
  const obsReady = obsPhase === "ready";
  const videoStartAllowed = canStartVideoStream(studio);
  elements.studioPrepareButton.disabled =
    studioActionBusy ||
    ["launching", "connecting"].includes(obsPhase);
  elements.studioStartButton.disabled =
    studioActionBusy ||
    !obsReady ||
    !["idle", "error"].includes(streamPhase) ||
    !videoStartAllowed;
  elements.studioStopButton.disabled =
    studioActionBusy || !["live", "unknown"].includes(streamPhase);
  elements.studioShowButton.disabled = !canRecoverObs(studio, studioRecoveryBusy);
  elements.studioAddSlotButton.disabled =
    studioActionBusy || !enabled || videoSelectionLocked(studio);
  elements.studioDropzone.setAttribute(
    "aria-disabled",
    String(!imageInputAvailable),
  );
  elements.studioFileInput.disabled = !imageInputAvailable;
  elements.studioFit.disabled =
    !active || !imageInputAvailable || videoSelectionLocked(studio);

  const warning =
    apply.kind === "failed" || apply.kind === "uncertain"
      ? apply.message || "画像の状態を確認してください。"
      : studio.video?.message || studio.obs?.message;
  elements.studioWarning.textContent = warning ?? "";
  elements.studioWarning.hidden = !warning;
}

function renderStudioVideo() {
  const video = studio.video ?? EMPTY_STUDIO_STATE.video;
  const configVideo = studio.config?.video ?? DEFAULT_CONFIG.studio.video;
  const locked = videoSelectionLocked(studio);
  const videoEnabled = Boolean(configVideo.enabled);
  const consented = Boolean(configVideo.consentVersion);
  const revision = Number(video.selectionRevision) || 0;

  elements.studioVideoEnabled.checked = videoEnabled;
  elements.studioVideoEnabled.disabled =
    studioActionBusy || ["disabling", "uncertain"].includes(video.phase);
  elements.studioVideoConsent.hidden = !studio.enabled || consented;
  elements.studioVideoSetup.hidden = !videoEnabled;
  elements.studioVideoPhase.textContent = videoPhaseLabel(video.phase);
  elements.studioVideoPhase.parentElement.dataset.state =
    video.phase === "prepared" || video.phase === "ready"
      ? "ready"
      : video.phase === "needs_attention" ||
          video.phase === "failed" ||
          video.phase === "uncertain" ||
          video.phase === "unsupported"
        ? "error"
        : video.phase === "preparing" || video.phase === "disabling"
          ? "busy"
          : "idle";
  elements.studioVideoDetail.textContent =
    video.message ||
    (videoEnabled
      ? "配信方法、土台シーン、映像を選択してください。"
      : "動画配信は無効です。");
  elements.studioVideoSummary.textContent = videoEnabled
    ? `${videoPhaseLabel(video.phase)}${videoPreviewReady(studio) ? " / プレビュー確認済み" : ""}`
    : "動画配信は無効です。";

  if (
    videoEnabled &&
    studio.obs?.phase === "ready" &&
    studioVideoCatalogs.baseScenes.length === 0
  ) {
    void loadStudioVideoBaseScenes(true);
  }

  if (!studioVideoPurposeDirty) {
    elements.studioVideoPurpose.value =
      video.purpose ?? configVideo.purpose ?? "camera";
  }
  elements.studioVideoPurpose.disabled = studioActionBusy || locked;
  renderVideoSelect(
    elements.studioVideoBaseScene,
    studioVideoCatalogs.baseScenes,
    "scene",
    configVideo.baseScene?.name,
    "シーンを選択",
  );
  elements.studioVideoBaseScene.disabled = studioActionBusy || locked;
  elements.studioVideoRefreshScenes.disabled =
    studioActionBusy || locked || studio.obs?.phase !== "ready";
  elements.studioVideoApplyPurpose.disabled =
    studioActionBusy ||
    locked ||
    !elements.studioVideoBaseScene.value;

  renderVideoSelect(
    elements.studioVideoPrimary,
    studioVideoCatalogs.primary,
    "target",
    null,
    video.selection?.primary?.name
      ? `現在: ${video.selection.primary.name}`
      : "映像候補を取得してください",
  );
  elements.studioVideoPrimary.disabled =
    studioActionBusy || locked || studioVideoCatalogs.primary.length === 0;
  elements.studioVideoRefreshPrimary.disabled =
    studioActionBusy || locked || !videoEnabled;
  elements.studioVideoUsePrimary.disabled =
    studioActionBusy || locked || !elements.studioVideoPrimary.value;
  const obsTargetPath = ["display", "window"].includes(
    elements.studioVideoPurpose.value,
  );
  elements.studioVideoConfirmObsTarget.hidden = !obsTargetPath;
  elements.studioVideoConfirmObsTarget.disabled = studioActionBusy || locked;

  const showOverlay = elements.studioVideoPurpose.value !== "camera";
  elements.studioVideoOverlayRole.hidden = !showOverlay;
  renderVideoSelect(
    elements.studioVideoOverlay,
    studioVideoCatalogs.overlay,
    "target",
    null,
    video.selection?.cameraOverlay?.name
      ? `現在: ${video.selection.cameraOverlay.name}`
      : "使用しない",
  );
  elements.studioVideoOverlay.disabled =
    studioActionBusy || locked || studioVideoCatalogs.overlay.length === 0;
  elements.studioVideoRefreshOverlay.disabled =
    studioActionBusy || locked || !showOverlay;
  elements.studioVideoUseOverlay.disabled =
    studioActionBusy || locked || !elements.studioVideoOverlay.value;
  elements.studioVideoClearOverlay.disabled =
    studioActionBusy || locked || !video.selection?.cameraOverlay;
  elements.studioVideoPreset.value =
    video.selection?.cameraOverlayPreset ??
    configVideo.cameraOverlayPreset ??
    "bottom_right";
  elements.studioVideoPreset.disabled =
    studioActionBusy || locked || !video.selection?.cameraOverlay;

  renderVideoSelect(
    elements.studioVideoMicrophone,
    studioVideoCatalogs.microphone,
    "target",
    null,
    video.selection?.microphone?.name
      ? `現在: ${video.selection.microphone.name}`
      : "使用しない",
  );
  elements.studioVideoMicrophone.disabled =
    studioActionBusy || locked || studioVideoCatalogs.microphone.length === 0;
  elements.studioVideoRefreshMicrophone.disabled =
    studioActionBusy || !videoEnabled;
  elements.studioVideoUseMicrophone.disabled =
    studioActionBusy || locked || !elements.studioVideoMicrophone.value;
  elements.studioVideoClearMicrophone.disabled =
    studioActionBusy || locked || !video.selection?.microphone;
  elements.studioVideoMuted.checked = Boolean(video.microphoneMuted);
  elements.studioVideoMuted.disabled =
    studioActionBusy ||
    !video.selection?.microphone ||
    !["prepared", "needs_preview", "needs_attention"].includes(video.phase);

  const hasRequiredSelection = Boolean(
    configVideo.baseScene && configVideo.primary,
  );
  elements.studioVideoPrepareButton.disabled =
    studioActionBusy ||
    !canPrepareVideo(studio) ||
    !hasRequiredSelection ||
    video.disableRequested;
  elements.studioVideoPreviewButton.disabled =
    studioActionBusy ||
    locked ||
    !video.composition?.prepared ||
    !["prepared", "needs_preview", "needs_attention"].includes(video.phase);
  elements.studioVideoMigration.disabled = studioActionBusy || locked;

  const previewCurrent =
    studioVideoPreviewUrl &&
    studioVideoPreviewRevision === revision &&
    videoPreviewReady(studio);
  if (!previewCurrent) {
    studioVideoPreviewUrl = "";
    studioVideoPreviewRevision = null;
  }
  elements.studioVideoPreview.hidden = !previewCurrent;
  elements.studioVideoPreviewPlaceholder.hidden = previewCurrent;
  if (previewCurrent) {
    elements.studioVideoPreview.src = studioVideoPreviewUrl;
  } else {
    elements.studioVideoPreview.removeAttribute("src");
  }
}

function renderVideoSelect(element, options, idField, selectedLabel, placeholder) {
  const current = element.value;
  element.replaceChildren(optionNode("", placeholder));
  for (const item of options) {
    element.append(
      optionNode(
        idField === "scene" ? item.selectionId : item.selectionId,
        `${item.label}${item.isCurrentProgramScene ? "（現在のシーン）" : ""}${
          item.available === false ? "（利用不可）" : ""
        }`,
      ),
    );
  }
  if (options.some((item) => item.selectionId === current)) {
    element.value = current;
    return;
  }
  const matchingLabel = selectedLabel
    ? options.find((item) => item.label === selectedLabel)
    : null;
  if (matchingLabel) {
    element.value = matchingLabel.selectionId;
  }
}

function renderStudioImage(slot) {
  const apply = studio.image?.apply ?? { kind: "idle" };
  const presentation = studioImagePresentation(slot, apply, studioActionBusy);
  elements.studioImageState.textContent = presentation.label;
  elements.studioImageState.parentElement.dataset.state = presentation.state;
  if (!slot) {
    elements.studioImageDetail.textContent = "スロットを追加してください";
  } else if (slot.current) {
    elements.studioImageDetail.textContent = slot.available
      ? `${slot.label} / ${slot.sourceName}`
      : slot.message || "OBS ソースを確認してください";
    elements.studioImageName.textContent = slot.current.originalName;
    elements.studioImageDimensions.textContent = `${slot.current.width} × ${slot.current.height} / ${formatBytes(
      slot.current.byteSize,
    )}`;
  } else {
    elements.studioImageDetail.textContent = slot.available
      ? `${slot.label} / 画像を選択`
      : slot.message || "OBS に接続すると画像を選択できます";
    elements.studioImageName.textContent = "画像なし";
    elements.studioImageDimensions.textContent = "-";
  }

  const asset = slot?.current;
  elements.studioImagePreview.hidden = !asset;
  elements.studioImagePlaceholder.hidden = Boolean(asset);
  if (!asset) {
    elements.studioImagePreview.removeAttribute("src");
    return;
  }
  loadStudioImageData(asset).then((url) => {
    if (activeStudioSlot()?.current?.id === asset.id && url) {
      elements.studioImagePreview.src = url;
      elements.studioImagePreview.alt = asset.originalName;
    }
  });
}

function renderStudioHistory(slot) {
  const renderKey = studioHistoryRenderKey(
    slot,
    studioActionBusy,
    studio.image?.apply?.kind,
  );
  if (renderKey === lastStudioHistoryRenderKey) return;
  lastStudioHistoryRenderKey = renderKey;
  elements.studioHistoryList.replaceChildren();
  if (!slot?.history?.length) {
    const empty = document.createElement("li");
    empty.className = "studio-history-empty";
    empty.textContent = "画像を適用すると履歴が残ります";
    elements.studioHistoryList.append(empty);
    return;
  }
  for (const entry of slot.history) {
    const item = document.createElement("li");
    item.className = "studio-history-item";
    const thumbnail = document.createElement("span");
    thumbnail.className = "studio-history-thumb";
    thumbnail.textContent = "画像";
    const copy = document.createElement("span");
    copy.className = "studio-history-copy";
    const name = document.createElement("strong");
    name.textContent = entry.originalName || "画像";
    const meta = document.createElement("span");
    meta.textContent = `${entry.width} × ${entry.height} ${
      entry.appliedAt ? "適用済み" : "未適用"
    }`;
    copy.append(name, meta);
    const button = document.createElement("button");
    button.type = "button";
    button.className = "button quiet";
    button.textContent =
      slot.currentAssetId === entry.assetId ? "再適用" : "戻す";
    button.disabled =
      studioActionBusy ||
      ["importing", "applying"].includes(studio.image?.apply?.kind);
    button.addEventListener("click", () => restoreStudioImage(entry.assetId));
    item.append(thumbnail, copy, button);
    elements.studioHistoryList.append(item);
    const asset =
      fallbackStudioAssets.get(entry.assetId) ?? {
        id: entry.assetId,
        slotId: slot.id,
        originalName: entry.originalName,
        _previewUrl: null,
      };
    loadStudioImageData(asset).then((url) => {
      if (!url) return;
      const image = document.createElement("img");
      image.alt = "";
      image.src = url;
      thumbnail.replaceChildren(image);
    });
  }
}

async function loadStudioImageData(asset) {
  if (!asset?.id) return "";
  if (asset._previewUrl) return asset._previewUrl;
  if (studioImageCache.has(asset.id)) return studioImageCache.get(asset.id);
  const pending = invoke("studio_image_data_url", {
    slotId: asset.slotId || activeStudioSlot()?.id,
    assetId: asset.id,
    thumbnail: true,
  })
    .then((url) => {
      studioImageCache.set(asset.id, url);
      return url;
    })
    .catch(() => "");
  studioImageCache.set(asset.id, pending);
  return pending;
}

function activeStudioSlot() {
  return (studio.image?.slots ?? []).find(
    (slot) => slot.id === studio.image?.activeSlotId,
  );
}

function optionNode(value, label) {
  const option = document.createElement("option");
  option.value = value;
  option.textContent = label;
  return option;
}

function studioSummaryText() {
  if (studio.obs?.phase !== "ready") return "OBS の準備が必要です。";
  if (studio.stream?.phase === "live") return "OBS 接続済み / 配信中";
  return `OBS 接続済み / シーン: ${studio.obs.scene ?? "-"}`;
}

function obsPhaseLabel(phase) {
  return (
    {
      not_installed: "未インストール",
      stopped: "未起動",
      launching: "起動中",
      connecting: "接続中",
      needs_attention: "OBS 側の確認が必要",
      ready: "接続済み",
      reconnecting: "再接続中",
      incompatible: "バージョン非対応",
    }[phase] ?? "未起動"
  );
}

function streamPhaseLabel(phase) {
  return (
    {
      idle: "待機中",
      starting: "開始中",
      live: "配信中",
      stopping: "停止中",
      error: "エラー",
      unknown: "状態を確認中",
    }[phase] ?? "待機中"
  );
}

function formatElapsed(milliseconds) {
  const total = Math.max(0, Math.floor((Number(milliseconds) || 0) / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  return [hours, minutes, seconds]
    .map((value) => String(value).padStart(2, "0"))
    .join(":");
}

function formatBytes(value) {
  const bytes = Number(value) || 0;
  return bytes < 1024 * 1024
    ? `${Math.max(1, Math.round(bytes / 1024))} KiB`
    : `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

function renderSnapshot(snapshot) {
  setControlValues(snapshot.config);
  paused = Boolean(snapshot.paused);
  renderPaused();
  renderStatus(snapshot.status);
  renderStats(DEFAULT_STATS);
  elements.sourceUrl.value = snapshot.lastUrl || snapshot.config.source.url || "";

  if (snapshot.warnings?.length) {
    elements.warningBanner.textContent = snapshot.warnings.join("\n");
    elements.warningBanner.hidden = false;
  } else {
    elements.warningBanner.hidden = true;
  }

  if (snapshot.previewUrl) {
    elements.preview.src = snapshot.previewUrl;
  }

  renderObs(snapshot.obs);
}

function renderPaused() {
  elements.pauseButton.textContent = paused ? "再開" : "一時停止";
  elements.pauseButton.setAttribute("aria-pressed", String(paused));
}

function postPreview(message) {
  const target = elements.preview.contentWindow;
  if (target) target.postMessage(message, "*");
}

function postConfig() {
  postPreview({ type: "config", config });
  postPreview({ type: "pause", paused });
}

function queuePatch(patch) {
  pendingPatch = mergeDeep(pendingPatch, patch);
  config = mergeDeep(config, patch);
  updateRangeLabels();
  postConfig();
  elements.saveState.textContent = "保存中";
  window.clearTimeout(patchTimer);
  patchTimer = window.setTimeout(flushPatch, 160);
}

async function flushPatch() {
  const patch = pendingPatch;
  if (!Object.keys(patch).length) return;
  const revision = ++patchRevision;
  pendingPatch = {};
  try {
    const saved = await invoke("set_config", { patch });
    if (revision === patchRevision) {
      config = clone(saved);
      updateRangeLabels();
      postConfig();
      elements.saveState.textContent = "保存しました";
    }
  } catch (error) {
    elements.saveState.textContent = "保存できませんでした";
    showToast(errorText(error), true);
    const snapshot = await invoke("get_snapshot");
    setControlValues(snapshot.config);
    postConfig();
  }
}

async function refreshStatus() {
  try {
    const response = await invoke("get_status");
    renderStatus(response.status);
    renderStats(response.stats, response);
    if (typeof response.paused === "boolean" && response.paused !== paused) {
      paused = response.paused;
      renderPaused();
      postPreview({ type: "pause", paused });
    }
  } catch {
    window.clearInterval(statusTimer);
  }
}

async function copyManualUrl() {
  try {
    const manualUrl = await invoke("obs_manual_url");
    await navigator.clipboard.writeText(manualUrl);
  } catch {
    showToast("OBS 用 URL をコピーできませんでした", true);
    return;
  }
  showToast("OBS 用 URL をコピーしました");
}

function parseList(text) {
  const result = [];
  const seen = new Set();
  for (const line of text.split(/\r?\n/)) {
    const value = line.trim();
    if (!value || seen.has(value)) continue;
    seen.add(value);
    result.push(value);
    if (result.length >= 500) break;
  }
  return result;
}

async function saveNgSettings() {
  const ngWords = parseList(elements.ngWords.value);
  const ngUsers = parseList(elements.ngUsers.value);
  elements.ngWords.value = ngWords.join("\n");
  elements.ngUsers.value = ngUsers.join("\n");
  queuePatch({ filter: { ngWords, ngUsers } });
  elements.ngCount.textContent = `${ngWords.length + ngUsers.length} 件`;
  await flushPatch();
  showToast("NG 設定を保存しました");
}

async function togglePause() {
  const next = !paused;
  try {
    await invoke("set_paused", { paused: next });
    paused = next;
    renderPaused();
    postPreview({ type: "pause", paused });
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function sendTestComment(event) {
  event.preventDefault();
  const text = elements.testText.value.trim();
  if (!text) {
    elements.testText.focus();
    return;
  }
  try {
    await invoke("send_test", { text });
    if (!isTauri) {
      postPreview({
        type: "chat",
        comment: {
          id: `test:${Date.now()}`,
          receivedAt: Date.now(),
          author: {
            id: "test:local",
            name: "テスト",
            nameColor: null,
            isOwner: false,
            isModerator: false,
            isMember: false,
            memberMonths: null,
          },
          runs: [{ type: "text", text }],
          text,
          superchat: null,
          membership: null,
          kind: "text",
        },
      });
      renderStats(fallback.stats, fallback);
    }
    elements.testForm.hidden = true;
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function clearOverlay() {
  try {
    await invoke("clear");
    postPreview({ type: "clear" });
    showToast("表示中のコメントを消去しました");
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function connectSource() {
  const url = elements.sourceUrl.value.trim();
  if (!url) {
    elements.sourceUrl.focus();
    showToast("配信 URL または replay:// のパスを入力してください", true);
    return;
  }
  try {
    await invoke("connect", { url });
    showToast("コメント取得を開始しました");
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function disconnectSource() {
  try {
    await invoke("disconnect");
    showToast("コメント取得を停止しました");
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function startMockDemo() {
  try {
    await invoke("connect", { url: "mock://demo" });
    showToast("30 秒のデモを開始しました");
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function setupObs() {
  elements.obsSetupButton.disabled = true;
  elements.obsSetupButton.textContent = "設定中";
  elements.obsMessage.textContent =
    "OBS の設定を確認し、ブラウザソースを追加しています。";
  try {
    const result = await invoke("obs_setup");
    renderObs({
      state: result.state ?? "ready",
      sourceName: result.sourceName,
      message: result.message,
    });
    elements.obsMessage.textContent = result.message;
    showToast(result.message);
  } catch (error) {
    let obs;
    try {
      const snapshot = await invoke("get_snapshot");
      obs = snapshot.obs;
    } catch {
      obs = null;
    }
    renderObs(
      obs ?? {
        state: "manual",
        sourceName: config.obs.sourceName,
        message: `${errorText(error)}\nOBS 用 URL をコピーできます。`,
      },
    );
    showToast(errorText(error), true);
  }
}

async function inspectFont() {
  const family = "M PLUS 1p";
  try {
    await Promise.race([
      document.fonts.load(`700 16px "${family}"`),
      new Promise((resolve) => window.setTimeout(resolve, 1500)),
    ]);
    const loaded = [...document.fonts].some(
      (face) =>
        face.family.replace(/^"|"$/g, "") === family && face.status === "loaded",
    );
    return {
      id: "font",
      label: "フォント読み込み",
      ok: loaded,
      message: loaded
        ? `${family} を読み込めました。`
        : `${family} を読み込めませんでした。システムフォントで表示します。`,
      action: loaded ? null : { id: "focus-font", label: "フォント設定" },
    };
  } catch (error) {
    return {
      id: "font",
      label: "フォント読み込み",
      ok: false,
      message: `フォント確認に失敗しました: ${errorText(error)}`,
      action: { id: "focus-font", label: "フォント設定" },
    };
  }
}

async function runCheckAction(action) {
  switch (action) {
    case "focus-url":
      elements.diagnosticsPanel.open = false;
      elements.sourceUrl.focus();
      elements.sourceUrl.scrollIntoView({ block: "center" });
      break;
    case "focus-font":
      elements.diagnosticsPanel.open = false;
      elements.fontFamily.focus();
      elements.fontFamily.scrollIntoView({ block: "center" });
      break;
    case "obs-setup":
      elements.diagnosticsPanel.open = true;
      await setupObs();
      await runDiagnostics();
      break;
    case "retry":
      await runDiagnostics();
      break;
    default:
      break;
  }
}

function renderDiagnostics(checks) {
  elements.diagnosticsList.replaceChildren();
  for (const check of checks) {
    const item = document.createElement("li");
    item.className = check.ok ? "check-item pass" : "check-item fail";

    const state = document.createElement("span");
    state.className = "check-state";
    state.textContent = check.ok ? "OK" : "要確認";

    const copy = document.createElement("div");
    const label = document.createElement("strong");
    label.textContent = check.label;
    const message = document.createElement("span");
    message.textContent = check.message;
    copy.append(label, message);

    item.append(state, copy);
    if (check.action) {
      const action = document.createElement("button");
      action.type = "button";
      action.className = "button quiet";
      action.textContent = check.action.label;
      action.addEventListener("click", () => {
        runCheckAction(check.action.id).catch((error) => {
          showToast(errorText(error), true);
        });
      });
      item.append(action);
    }
    elements.diagnosticsList.append(item);
  }
  const passed = checks.filter((check) => check.ok).length;
  elements.diagnosticsSummary.textContent = `${passed}/${checks.length} OK`;
  elements.diagnosticsMessage.textContent =
    passed === checks.length
      ? "すべての項目を確認できました。"
      : "要確認の項目を上から確認してください。";
}

async function runDiagnostics() {
  elements.runDiagnosticsButton.disabled = true;
  elements.diagnosticsSummary.textContent = "確認中";
  elements.diagnosticsMessage.textContent = "処理を確認しています。";
  elements.diagnosticsList.replaceChildren();
  try {
    const backendChecks = await invoke("run_diagnostics");
    const fontCheck = await inspectFont();
    const checks = backendChecks.filter((check) => check.id !== "font");
    const fontIndex = Math.min(4, checks.length);
    checks.splice(fontIndex, 0, fontCheck);
    renderDiagnostics(checks);
  } catch (error) {
    elements.diagnosticsSummary.textContent = "失敗";
    elements.diagnosticsMessage.textContent = errorText(error);
  } finally {
    elements.runDiagnosticsButton.disabled = false;
  }
}

async function openLogs() {
  try {
    await invoke("open_logs");
    showToast("ログフォルダを開きました");
  } catch (error) {
    showToast(errorText(error), true);
  }
}

async function refreshStudio() {
  try {
    const snapshot = await invoke("studio_get_snapshot");
    setStudioSnapshot(snapshot);
  } catch (error) {
    elements.studioSummary.textContent = errorText(error);
  }
}

async function runStudioAction(action, recover) {
  if (studioActionBusy) return false;
  studioActionBusy = true;
  renderStudio();
  try {
    const response = await action();
    if (response?.snapshot) {
      setStudioSnapshot(response.snapshot);
    } else if (response?.revision !== undefined) {
      setStudioSnapshot(response);
    }
    await refreshStudio();
    return true;
  } catch (error) {
    let recovered = false;
    if (recover) {
      try {
        recovered = await recover(error);
      } catch (recoveryError) {
        error = recoveryError;
      }
    }
    if (!recovered) showToast(errorText(error), true);
    await refreshStudio();
    return false;
  } finally {
    studioActionBusy = false;
    renderStudio();
  }
}

async function loadStudioVideoBaseScenes(silent = false) {
  if (studioVideoCatalogLoading.has("scenes")) return;
  if (!silent) {
    studioActionBusy = true;
    renderStudio();
  }
  studioVideoCatalogLoading.add("scenes");
  try {
    studioVideoCatalogs.baseScenes = await invoke(
      "studio_video_list_base_scenes",
    );
  } catch (error) {
    if (!silent) showToast(errorText(error), true);
  } finally {
    studioVideoCatalogLoading.delete("scenes");
    if (!silent) {
      studioActionBusy = false;
      await refreshStudio();
      renderStudio();
    } else {
      renderStudioVideo();
    }
  }
}

async function setStudioVideoPurpose() {
  const purpose = elements.studioVideoPurpose.value;
  const baseSceneSelectionId = elements.studioVideoBaseScene.value;
  if (!baseSceneSelectionId) {
    showToast("土台にするシーンを選択してください", true);
    return;
  }
  studioVideoCatalogs.primary = [];
  studioVideoCatalogs.overlay = [];
  const applied = await runStudioAction(
    () =>
      invoke("studio_video_set_purpose", {
        purpose,
        baseSceneSelectionId,
      }),
    async (error) => {
      if (errorCode(error) !== "VIDEO_TARGET_CATALOG_EXPIRED") return false;
      await loadStudioVideoBaseScenes(true);
      showToast(
        "シーン一覧を更新しました。土台にするシーンを選び直してください",
        true,
      );
      return true;
    },
  );
  if (applied) studioVideoPurposeDirty = false;
  renderStudioVideo();
}

async function loadStudioVideoTargets(role) {
  const key =
    role === "camera_overlay"
      ? "overlay"
      : role === "microphone"
        ? "microphone"
        : "primary";
  if (studioVideoCatalogLoading.has(key) || studioActionBusy) return;
  studioActionBusy = true;
  renderStudio();
  studioVideoCatalogLoading.add(key);
  try {
    studioVideoCatalogs[key] = await invoke("studio_video_list_targets", {
      role,
    });
    if (studioVideoCatalogs[key].length === 0) {
      showToast("利用できる映像候補がありません。OBS の権限を確認してください", true);
    }
  } catch (error) {
    showToast(errorText(error), true);
  } finally {
    studioVideoCatalogLoading.delete(key);
    studioActionBusy = false;
    await refreshStudio();
    renderStudio();
  }
}

async function selectStudioVideoTarget(role) {
  const key =
    role === "camera_overlay"
      ? "overlay"
      : role === "microphone"
        ? "microphone"
        : "primary";
  const selectionId = elements[
    key === "overlay"
      ? "studioVideoOverlay"
      : key === "microphone"
        ? "studioVideoMicrophone"
        : "studioVideoPrimary"
  ].value;
  if (!selectionId) return;
  await runStudioAction(() =>
    invoke("studio_video_select_target", { role, selectionId }),
  );
}

async function clearStudioVideoRole(role) {
  await runStudioAction(() =>
    invoke("studio_video_clear_role", { role }),
  );
}

async function confirmStudioObsTarget() {
  await runStudioAction(() => invoke("studio_video_confirm_obs_target"));
}

async function changeStudioVideoPreset() {
  const preset = elements.studioVideoPreset.value;
  await runStudioAction(() =>
    invoke("studio_video_set_overlay_preset", {
      preset,
    }),
  );
}

async function acceptStudioVideoTerms() {
  if (!elements.studioVideoConsentCheckbox.checked) {
    showToast("映像・音声の取得条件への同意が必要です", true);
    return;
  }
  studioActionBusy = true;
  renderStudio();
  try {
    await invoke("studio_video_accept_terms", {
      consentVersion: "2026-12-12",
    });
    const snapshot = await invoke("studio_video_enable", { enabled: true });
    setStudioSnapshot(snapshot);
  } catch (error) {
    showToast(errorText(error), true);
  } finally {
    studioActionBusy = false;
    await refreshStudio();
    renderStudio();
  }
}

async function toggleStudioVideoEnabled() {
  const enabled = elements.studioVideoEnabled.checked;
  if (enabled && !studio.config?.video?.consentVersion) {
    elements.studioVideoEnabled.checked = false;
    elements.studioVideoConsent.hidden = false;
    elements.studioVideoConsentCheckbox.focus();
    return;
  }
  await runStudioAction(() =>
    invoke("studio_video_enable", { enabled }),
  );
}

async function prepareStudioVideo() {
  if (studioActionBusy || !canPrepareVideo(studio)) return;
  studioActionBusy = true;
  renderStudio();
  try {
    const result = await invoke("studio_video_prepare", {
      migrationAccepted: elements.studioVideoMigration.checked,
    });
    if (result?.preview?.dataUrl) {
      studioVideoPreviewUrl = result.preview.dataUrl;
      studioVideoPreviewRevision = studio.video?.selectionRevision ?? null;
    }
  } catch (error) {
    showToast(errorText(error), true);
  } finally {
    studioActionBusy = false;
    await refreshStudio();
    if (studioVideoPreviewUrl) {
      studioVideoPreviewRevision = studio.video?.selectionRevision ?? null;
    }
    renderStudio();
  }
}

async function previewStudioVideo() {
  if (studioActionBusy) return;
  studioActionBusy = true;
  renderStudio();
  try {
    const frame = await invoke("studio_video_preview");
    if (frame?.dataUrl) {
      studioVideoPreviewUrl = frame.dataUrl;
      studioVideoPreviewRevision = studio.video?.selectionRevision ?? null;
    }
  } catch (error) {
    showToast(errorText(error), true);
  } finally {
    studioActionBusy = false;
    await refreshStudio();
    renderStudio();
  }
}

async function toggleStudioVideoMuted() {
  if (studioActionBusy) return;
  const muted = elements.studioVideoMuted.checked;
  try {
    const snapshot = await invoke("studio_video_set_microphone_muted", {
      muted,
    });
    if (snapshot?.revision !== undefined) setStudioSnapshot(snapshot);
  } catch (error) {
    elements.studioVideoMuted.checked = !muted;
    showToast(errorText(error), true);
    await refreshStudio();
  }
}

async function prepareStudioAfterEnable() {
  if (!studio.enabled || studioActionBusy) return;
  studioActionBusy = true;
  renderStudio();
  try {
    const snapshot = await invoke("studio_prepare");
    if (snapshot?.revision !== undefined) {
      setStudioSnapshot(snapshot);
    }
  } catch (error) {
    showToast(errorText(error), true);
  } finally {
    studioActionBusy = false;
    await refreshStudio();
    renderStudio();
  }
}

async function toggleStudioEnabled() {
  const enabled = elements.studioEnabled.checked;
  let prepareAfterSave = false;
  elements.studioEnabled.disabled = true;
  try {
    const saved = await invoke("set_config", {
      patch: { studio: { enabled } },
    });
    config = clone(saved);
    studio.enabled = enabled;
    studio.config = clone(saved.studio);
    if (!enabled) {
      studio.obs = createStudioState(EMPTY_STUDIO_STATE).obs;
      studio.stream = createStudioState(EMPTY_STUDIO_STATE).stream;
    } else {
      prepareAfterSave = true;
    }
    elements.saveState.textContent = "保存しました";
    await refreshStudio();
  } catch (error) {
    showToast(errorText(error), true);
    elements.studioEnabled.checked = !enabled;
  } finally {
    elements.studioEnabled.disabled = false;
    renderStudio();
  }
  if (prepareAfterSave) {
    void prepareStudioAfterEnable();
  }
}

async function showObsRecovery() {
  if (!canRecoverObs(studio, studioRecoveryBusy)) return;
  studioRecoveryBusy = true;
  renderStudio();
  try {
    const outcome = await Promise.race([
      invoke("studio_show_obs").then(() => "done"),
      new Promise((resolve) => window.setTimeout(() => resolve("timeout"), 3000)),
    ]);
    if (outcome === "timeout") {
      showToast(
        "OBS の表示応答を確認できませんでした。OBS の状態を確認して再試行してください",
        true,
      );
    }
  } catch (error) {
    showToast(errorText(error), true);
  } finally {
    studioRecoveryBusy = false;
    renderStudio();
  }
}

function selectStudioSlot() {
  studio.image.activeSlotId = elements.studioSlotSelect.value || null;
  renderStudio();
}

function openStudioSlotDialog() {
  elements.studioSlotMode.value = "managed";
  elements.studioSlotLabel.value = `画像 ${(studio.image?.slots?.length ?? 0) + 1}`;
  elements.studioSlotSource.value = "";
  elements.studioSlotScene.value = studio.obs?.scene ?? "";
  elements.studioSlotConfirm.checked = false;
  elements.studioBindFields.hidden = true;
  if (!elements.studioSlotDialog.open) {
    elements.studioSlotDialog.showModal();
  }
  elements.studioSlotLabel.focus();
}

function updateStudioSlotMode() {
  const bound = elements.studioSlotMode.value === "bound";
  elements.studioBindFields.hidden = !bound;
  if (bound) elements.studioSlotSource.focus();
}

async function submitStudioSlot(event) {
  event.preventDefault();
  const label = elements.studioSlotLabel.value.trim();
  if (!label) {
    elements.studioSlotLabel.focus();
    return;
  }
  const mode = elements.studioSlotMode.value;
  if (mode === "bound") {
    const sourceName = elements.studioSlotSource.value.trim();
    if (!sourceName || !elements.studioSlotConfirm.checked) {
      showToast("ソース名を確認し、変更の許可へチェックしてください", true);
      return;
    }
    elements.studioSlotDialog.close();
    await runStudioAction(() =>
      invoke("studio_bind_image_source", {
        slotId:
          activeStudioSlot()?.id ??
          globalThis.crypto?.randomUUID?.() ??
          `slot-${Date.now()}`,
        sourceName,
        sceneName: elements.studioSlotScene.value.trim() || null,
        manageTransform: true,
      }),
    );
    return;
  }
  elements.studioSlotDialog.close();
  await runStudioAction(() =>
    invoke("studio_create_managed_slot", {
      label,
      fit: elements.studioFit.value || "contain",
    }),
  );
}

function pickStudioImage() {
  const slot = activeStudioSlot();
  if (!studio.enabled) return;
  if (!slot) {
    showToast("先に画像スロットを追加してください", true);
    return;
  }
  if (!canApplyImage(studio) || studioActionBusy || elements.studioFileInput.disabled) {
    showToast("画像の取り込みまたは適用が完了してから選択してください", true);
    return;
  }
  elements.studioFileInput.click();
}

async function handleStudioFile(file) {
  if (!file || !studio.enabled) return;
  const slot = activeStudioSlot();
  if (!slot) {
    showToast("先に画像スロットを追加してください", true);
    return;
  }
  if (!isSupportedStudioImageFile(file)) {
    showToast("PNG または JPEG を選択してください", true);
    return;
  }
  if (file.size > 20 * 1024 * 1024) {
    showToast("画像は 20 MiB 以下にしてください", true);
    return;
  }
  await runStudioAction(async () => {
    studio.image.apply = {
      kind: "importing",
      slotId: slot.id,
      progress: null,
    };
    renderStudio();
    const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
    const imported = await invoke("studio_import_image", {
      slotId: slot.id,
      originalName: file.name,
      bytes,
    });
    if (imported.warning) showToast(imported.warning, true);
    studio.image.apply = {
      kind: "applying",
      slotId: slot.id,
      assetId: imported.asset.id,
    };
    renderStudio();
    const result = await invoke("studio_apply_image", {
      slotId: slot.id,
      assetId: imported.asset.id,
    });
    showToast(result.message || "画像を適用しました");
    return null;
  });
}

async function restoreStudioImage(assetId) {
  const slot = activeStudioSlot();
  if (!slot || studioActionBusy) return;
  await runStudioAction(() =>
    invoke("studio_restore_image", {
      slotId: slot.id,
      assetId,
    }),
  );
}

async function changeStudioFit() {
  const slot = activeStudioSlot();
  if (!slot || studioActionBusy) return;
  const fit = elements.studioFit.value;
  await runStudioAction(() =>
    invoke("studio_set_image_fit", {
      slotId: slot.id,
      fit,
    }),
  );
}

function bindRange(element, createPatch) {
  element.addEventListener("input", () => {
    queuePatch(createPatch(element.value));
  });
}

function bindEvents() {
  bindRange(elements.duration, (value) => ({
    overlay: { durationMs: Number(value) },
  }));
  bindRange(elements.size, (value) => ({
    overlay: { sizeScale: { medium: Number(value) } },
  }));
  bindRange(elements.density, (value) => ({
    overlay: { spawnPerSecond: Number(value) },
  }));
  bindRange(elements.opacity, (value) => ({
    overlay: { opacity: Number(value) / 100 },
  }));
  bindRange(elements.stroke, (value) => ({
    overlay: { strokeWidth: Number(value) },
  }));
  bindRange(elements.cooldown, (value) => ({
    filter: { sameUserCooldownMs: Number(value) },
  }));

  elements.fontFamily.addEventListener("change", () => {
    queuePatch({ overlay: { fontFamily: elements.fontFamily.value } });
  });
  elements.showAuthor.addEventListener("change", () => {
    queuePatch({ overlay: { showAuthor: elements.showAuthor.value } });
  });
  elements.laneAlign.addEventListener("change", () => {
    queuePatch({ overlay: { laneAlign: elements.laneAlign.value } });
  });
  elements.palette.addEventListener("change", () => {
    queuePatch({ overlay: { palette: elements.palette.value } });
  });
  elements.customColor.addEventListener("input", () => {
    queuePatch({ overlay: { customColor: elements.customColor.value } });
  });
  elements.superchatMode.addEventListener("change", () => {
    queuePatch({ superchat: { mode: elements.superchatMode.value } });
  });
  elements.membershipShow.addEventListener("change", () => {
    queuePatch({ membership: { show: elements.membershipShow.checked } });
  });
  elements.commandsEnabled.addEventListener("change", () => {
    queuePatch({ commands: { enabled: elements.commandsEnabled.checked } });
  });

  elements.pauseButton.addEventListener("click", togglePause);
  elements.testButton.addEventListener("click", () => {
    elements.testForm.hidden = !elements.testForm.hidden;
    if (!elements.testForm.hidden) elements.testText.focus();
  });
  elements.testForm.addEventListener("submit", sendTestComment);
  elements.clearButton.addEventListener("click", clearOverlay);
  elements.saveNgButton.addEventListener("click", saveNgSettings);
  elements.runDiagnosticsButton.addEventListener("click", runDiagnostics);
  elements.openLogsButton.addEventListener("click", openLogs);
  elements.copyUrlButton.addEventListener("click", copyManualUrl);
  elements.updateLaterButton.addEventListener("click", () => {
    elements.updateDialog.close();
  });
  elements.updateInstallButton.addEventListener("click", installAvailableUpdate);
  elements.obsSetupButton.addEventListener("click", setupObs);
  elements.studioEnabled.addEventListener("change", toggleStudioEnabled);
  elements.studioPrepareButton.addEventListener("click", () =>
    runStudioAction(() => invoke("studio_prepare")),
  );
  elements.studioStartButton.addEventListener("click", () =>
    runStudioAction(() => invoke("studio_start_stream")),
  );
  elements.studioStopButton.addEventListener("click", () =>
    runStudioAction(() => invoke("studio_stop_stream")),
  );
  elements.studioShowButton.addEventListener("click", showObsRecovery);
  elements.studioVideoEnabled.addEventListener("change", toggleStudioVideoEnabled);
  elements.studioVideoConsentButton.addEventListener("click", acceptStudioVideoTerms);
  elements.studioVideoRefreshScenes.addEventListener("click", () =>
    loadStudioVideoBaseScenes(false),
  );
  elements.studioVideoApplyPurpose.addEventListener("click", setStudioVideoPurpose);
  elements.studioVideoPurpose.addEventListener("change", () => {
    studioVideoPurposeDirty = true;
  });
  elements.studioVideoRefreshPrimary.addEventListener("click", () =>
    loadStudioVideoTargets("primary"),
  );
  elements.studioVideoUsePrimary.addEventListener("click", () =>
    selectStudioVideoTarget("primary"),
  );
  elements.studioVideoConfirmObsTarget.addEventListener(
    "click",
    confirmStudioObsTarget,
  );
  elements.studioVideoRefreshOverlay.addEventListener("click", () =>
    loadStudioVideoTargets("camera_overlay"),
  );
  elements.studioVideoUseOverlay.addEventListener("click", () =>
    selectStudioVideoTarget("camera_overlay"),
  );
  elements.studioVideoClearOverlay.addEventListener("click", () =>
    clearStudioVideoRole("camera_overlay"),
  );
  elements.studioVideoRefreshMicrophone.addEventListener("click", () =>
    loadStudioVideoTargets("microphone"),
  );
  elements.studioVideoUseMicrophone.addEventListener("click", () =>
    selectStudioVideoTarget("microphone"),
  );
  elements.studioVideoClearMicrophone.addEventListener("click", () =>
    clearStudioVideoRole("microphone"),
  );
  elements.studioVideoPreset.addEventListener("change", changeStudioVideoPreset);
  elements.studioVideoPrepareButton.addEventListener("click", prepareStudioVideo);
  elements.studioVideoPreviewButton.addEventListener("click", previewStudioVideo);
  elements.studioVideoMuted.addEventListener("change", toggleStudioVideoMuted);
  for (const select of [
    elements.studioVideoPrimary,
    elements.studioVideoOverlay,
    elements.studioVideoMicrophone,
  ]) {
    select.addEventListener("change", renderStudioVideo);
  }
  elements.studioSlotSelect.addEventListener("change", selectStudioSlot);
  elements.studioAddSlotButton.addEventListener("click", openStudioSlotDialog);
  elements.studioSlotMode.addEventListener("change", updateStudioSlotMode);
  elements.studioSlotForm.addEventListener("submit", submitStudioSlot);
  elements.studioSlotCancel.addEventListener("click", () =>
    elements.studioSlotDialog.close(),
  );
  elements.studioFit.addEventListener("change", changeStudioFit);
  elements.studioDropzone.addEventListener("click", pickStudioImage);
  elements.studioDropzone.addEventListener("keydown", (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      pickStudioImage();
    }
  });
  elements.studioFileInput.addEventListener("change", () => {
    const file = elements.studioFileInput.files?.[0];
    elements.studioFileInput.value = "";
    handleStudioFile(file);
  });
  elements.studioFileInput.addEventListener("click", (event) => {
    event.stopPropagation();
  });
  elements.studioDropzone.addEventListener("dragover", (event) => {
    event.preventDefault();
    const acceptsFile = !elements.studioFileInput.disabled && Boolean(activeStudioSlot());
    if (event.dataTransfer) event.dataTransfer.dropEffect = acceptsFile ? "copy" : "none";
    elements.studioDropzone.dataset.dragging = String(acceptsFile);
  });
  elements.studioDropzone.addEventListener("dragleave", (event) => {
    if (!elements.studioDropzone.contains(event.relatedTarget)) {
      elements.studioDropzone.dataset.dragging = "false";
    }
  });
  elements.studioDropzone.addEventListener("drop", (event) => {
    event.preventDefault();
    elements.studioDropzone.dataset.dragging = "false";
    if (elements.studioFileInput.disabled || !activeStudioSlot()) {
      showToast("先に画像スロットを追加し、ほかの画像処理の完了を待ってください", true);
      return;
    }
    const files = [...(event.dataTransfer?.files ?? [])];
    if (files.length > 1) {
      showToast("複数ファイルのうち最初の 1 件だけを使用します");
    }
    handleStudioFile(files[0]);
  });
  elements.connectButton.addEventListener("click", connectSource);
  elements.disconnectButton.addEventListener("click", disconnectSource);
  elements.mockDemoButton.addEventListener("click", startMockDemo);
  elements.sourceUrl.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      connectSource();
    }
  });
  elements.preview.addEventListener("load", () => {
    elements.previewEmpty.hidden = true;
    postConfig();
  });
  elements.preview.addEventListener("error", () => {
    elements.previewEmpty.hidden = false;
  });
}

async function listenForNativeEvents() {
  if (!tauriEvents?.listen) return;
  await tauriEvents.listen("status", (event) => {
    renderStatus(event.payload);
  });
  await tauriEvents.listen("stats", (event) => {
    renderStats(event.payload);
  });
  await tauriEvents.listen("pause", (event) => {
    paused = Boolean(event.payload);
    renderPaused();
    postPreview({ type: "pause", paused });
  });
  await tauriEvents.listen("clear", () => {
    postPreview({ type: "clear" });
  });
  await tauriEvents.listen("update-available", (event) => {
    showUpdateNotice(event.payload);
  });
  await tauriEvents.listen("studio://state", (event) => {
    const payload = event.payload?.snapshot ?? event.payload;
    if (payload?.revision !== undefined) {
      setStudioSnapshot(payload);
    }
  });
  const pendingUpdate = await invoke("get_update_notice");
  if (pendingUpdate) {
    showUpdateNotice(pendingUpdate);
  }
}

async function init() {
  bindEvents();
  try {
    const snapshot = await invoke("get_snapshot");
    renderSnapshot(snapshot);
    if (!snapshot.previewUrl) {
      elements.previewEmpty.hidden = false;
    }
  } catch (error) {
    elements.previewEmpty.hidden = false;
    showToast(errorText(error), true);
  }

  await refreshStatus();
  statusTimer = window.setInterval(refreshStatus, 1500);
  await refreshStudio();
  studioTimer = window.setInterval(refreshStudio, 2000);
  listenForNativeEvents().catch(() => {});
  document.documentElement.dataset.nicoflow = "ready";
}

window.__nicoflowGui = {
  getConfig: () => clone(config),
  getPaused: () => paused,
  postConfig,
};

init().catch((error) => {
  elements.previewEmpty.hidden = false;
  showToast(errorText(error), true);
});

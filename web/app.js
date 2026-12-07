const DEFAULT_CONFIG = {
  version: 1,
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
  server: { port: 8787, token: "preview" },
  obs: { autoSetup: true, sourceName: "NicoFlow" },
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
  overlayUrl: "../overlay/index.html?preview=1&demo=1",
  manualUrl: "../overlay/index.html",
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
  manualUrl: document.querySelector("#manual-overlay-url"),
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
};

let config = clone(DEFAULT_CONFIG);
let paused = false;
let pendingPatch = {};
let patchTimer = 0;
let patchRevision = 0;
let toastTimer = 0;
let statusTimer = 0;
let manualUrl = fallback.manualUrl;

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
        "OBS 自動設定はデスクトップアプリで利用できます。手動設定用 URL をコピーしてください。",
    },
    lastUrl: fallback.lastUrl,
    paused: fallback.paused,
    overlayUrl: fallback.overlayUrl,
    warnings: clone(fallback.warnings),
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
      return fallback.manualUrl;
    case "get_update_notice":
      return null;
    case "obs_setup":
      throw new Error(
        "OBS 自動設定はデスクトップアプリで利用できます。手動設定用 URL をコピーしてください。",
      );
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
  if (error?.message) return error.message;
  if (error?.error) return error.error;
  try {
    return JSON.stringify(error);
  } catch {
    return "処理に失敗しました";
  }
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
    manual:
      "OBS に自動で追加できませんでした。手動設定用 URL をコピーしてください。",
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

  if (snapshot.overlayUrl) {
    elements.preview.src = snapshot.overlayUrl;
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
    await navigator.clipboard.writeText(manualUrl);
  } catch {
    elements.manualUrl.focus();
    elements.manualUrl.select();
    document.execCommand("copy");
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
        message: `${errorText(error)}\n手動設定用 URL を利用できます。`,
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
    if (!snapshot.overlayUrl) {
      elements.previewEmpty.hidden = false;
    }
  } catch (error) {
    elements.previewEmpty.hidden = false;
    showToast(errorText(error), true);
  }

  try {
    manualUrl = await invoke("obs_manual_url");
  } catch {
    manualUrl = fallback.manualUrl;
  }
  elements.manualUrl.value = manualUrl;

  await refreshStatus();
  statusTimer = window.setInterval(refreshStatus, 1500);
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

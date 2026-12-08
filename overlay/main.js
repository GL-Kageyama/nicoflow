import { parse as parseCommand } from "./command.js";
import { congestionDurationMs } from "./congestion.js";
import { collectDeleteTargets, rememberLimited } from "./deletion.js";
import { FixedManager } from "./fixed.js";
import { LaneAllocator } from "./lane.js";
import { ensureFonts, measureRuns } from "./measure.js";
import { buildDemoScript, MockSource } from "./mock.js";
import { scrollDurationMs } from "./speed.js";
import { pinDurationMs, scrollDecorationWidth } from "./superchat.js";
import {
  applyStyleVars,
  createCommentEl,
  createFixedEl,
  createPinEl,
} from "./render.js";

const DEFAULT_CONFIG = {
  overlay: {
    durationMs: 6000,
    baseSizeRatio: 0.042,
    sizeScale: { small: 0.66, medium: 1.0, big: 1.6 },
    lineGap: 0.18,
    opacity: 1.0,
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
    fontFamily: '"M PLUS 1p"',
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
      "color",
      "@",
    ],
  },
};

const COMMAND_COLORS = {
  red: "#ff3030",
  blue: "#6b9cff",
  green: "#66ff77",
  yellow: "#ffef55",
  purple: "#d180ff",
  cyan: "#5effff",
  white: "#ffffff",
  black: "#111111",
};

const query = new URLSearchParams(location.search);
const preview = query.get("preview") === "1" || location.pathname === "/preview";
const demoMode = query.get("demo") === "1";
const benchMode = query.get("bench") === "1";
const root = document.querySelector("#overlay");
const pinLayer = document.querySelector("#pin-layer");
const benchStatus = document.querySelector("#bench-status");

const S = {
  cfg: DEFAULT_CONFIG,
  W: window.innerWidth,
  H: window.innerHeight,
  laneOffset: 0,
  active: new Map(),
  queue: [],
  pins: [],
  pinQueue: [],
  fixedActive: new Map(),
  known: new Set(),
  deletedIds: new Set(),
  deletedAuthors: new Set(),
  lanes: new LaneAllocator({
    width: window.innerWidth,
    lineHeight: 45,
    laneCount: 1,
  }),
  fixed: new FixedManager(),
  tokens: 1,
  paused: false,
  pauseAt: 0,
  lastFrame: 0,
  droppedLocal: 0,
  lastReceivedAt: 0,
  demo: null,
  demoDone: false,
  ws: null,
  wsRetry: 0,
  wsTimer: 0,
  statsTimer: 0,
  controlTimer: 0,
  errors: [],
};

function mergeConfig(next) {
  return {
    ...S.cfg,
    ...next,
    overlay: { ...S.cfg.overlay, ...(next?.overlay ?? {}) },
    superchat: { ...S.cfg.superchat, ...(next?.superchat ?? {}) },
    membership: { ...S.cfg.membership, ...(next?.membership ?? {}) },
    commands: { ...S.cfg.commands, ...(next?.commands ?? {}) },
  };
}

function geometry() {
  const overlay = S.cfg.overlay;
  const top = S.H * clamp(overlay.topMarginRatio, 0, 0.3);
  const bottom = S.H * clamp(overlay.bottomMarginRatio, 0, 0.3);
  const usable = Math.max(1, S.H - top - bottom);
  const base = Math.max(1, overlay.baseSizeRatio * S.H);
  const lineHeight = Math.max(1, base * (1 + overlay.lineGap));
  const laneCount = Math.max(1, Math.floor(usable / lineHeight));
  const lanesHeight = laneCount * lineHeight;
  let laneOffset = top;

  if (overlay.laneAlign === "center") {
    laneOffset = top + Math.max(0, (usable - lanesHeight) / 2);
  } else if (overlay.laneAlign === "bottom") {
    laneOffset = top + Math.max(0, usable - lanesHeight);
  }

  S.laneOffset = laneOffset;
  S.lanes.configure({
    width: S.W,
    lineHeight,
    laneCount,
    gap: 24,
  });
  rebuildFixedBands();
}

function applyConfig(next) {
  S.cfg = mergeConfig(next);
  applyStyleVars(S.cfg);
  geometry();
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, Number.isFinite(value) ? value : min));
}

function fontFor(fontSize) {
  const overlay = S.cfg.overlay;
  return {
    fontSize,
    family: overlay.fontFamily.replace(/^"|"$/g, ""),
    weight: overlay.fontWeight,
    letterSpacing: overlay.letterSpacing,
  };
}

function layoutFor(comment) {
  const overlay = S.cfg.overlay;
  const base = Math.max(1, overlay.baseSizeRatio * S.H);
  const size = comment.command?.size || "medium";
  const nominal = base * (overlay.sizeScale[size] ?? 1);
  let fontSize = nominal;

  if (overlay.autoShrinkLong) {
    const limit = S.W * 1.15;
    if (measureRuns(comment.runs, fontFor(fontSize)) > limit) {
      let lo = nominal * 0.6;
      let hi = nominal;
      for (let i = 0; i < 8; i++) {
        const mid = (lo + hi) / 2;
        if (measureRuns(comment.runs, fontFor(mid)) > limit) hi = mid;
        else lo = mid;
      }
      fontSize = lo;
    }
  }

  const textWidth = measureRuns(comment.runs, fontFor(fontSize));
  const width = Math.max(
    1,
    textWidth + scrollDecorationWidth(fontSize, comment, S.cfg.superchat.mode),
  );
  const span = Math.max(1, Math.round(fontSize / base));
  return { sizePx: fontSize, width, span };
}

function durationFor(comment) {
  return comment.command?.durationMs || S.cfg.overlay.durationMs;
}

function scrollDurationFor(comment, width) {
  const duration = scrollDurationMs({
    viewportWidth: S.W,
    contentWidth: width,
    baseDurationMs: S.cfg.overlay.durationMs,
    overrideDurationMs: comment.command?.durationMs,
  });
  return congestionDurationMs({
    durationMs: duration,
    queueDepth: S.queue.length,
    backlogMax: S.cfg.overlay.backlogMax,
    overrideDurationMs: comment.command?.durationMs,
  });
}

function prepareComment(comment) {
  if (!comment || comment.id == null || !Array.isArray(comment.runs)) return null;
  const parsed = parseCommand(comment.text ?? "", S.cfg.commands);
  if (!parsed.text.trim()) return null;
  const color = parsed.spec.color
    ? (COMMAND_COLORS[parsed.spec.color] || parsed.spec.color)
    : null;
  return {
    ...comment,
    text: parsed.text,
    runs: [{ type: "text", text: parsed.text }],
    color,
    command: parsed.spec,
  };
}

function enqueueComment(raw) {
  const comment = prepareComment(raw);
  if (!comment || S.known.has(comment.id)) return;
  if (S.deletedIds.has(comment.id) || S.deletedAuthors.has(comment.author?.id)) return;
  if (comment.kind === "membership" && !S.cfg.membership.show) return;
  S.lastReceivedAt = Date.now();

  if (comment.superchat) {
    if (S.cfg.superchat.mode === "off") {
      S.droppedLocal += 1;
      return;
    }
    if (S.cfg.superchat.mode === "pin") {
      S.known.add(comment.id);
      S.pinQueue.push(comment);
      if (S.pinQueue.length > 50) {
        const dropped = S.pinQueue.shift();
        S.known.delete(dropped.id);
        S.droppedLocal += 1;
      }
      return;
    }
  }

  S.known.add(comment.id);
  S.queue.push(comment);
  if (S.queue.length > S.cfg.overlay.backlogMax) {
    const dropped = S.queue.shift();
    S.known.delete(dropped.id);
    S.droppedLocal += 1;
  }
}

function refillTokens(dt) {
  const rate = S.cfg.overlay.spawnPerSecond / 1000;
  const maxTokens = Math.max(1, S.cfg.overlay.spawnPerSecond * 0.3);
  S.tokens = Math.min(S.tokens + rate * dt, maxTokens);
}

function drainQueue(now) {
  spawnPins(now);

  while (
    S.queue.length
    && S.tokens >= 1
    && S.active.size < S.cfg.overlay.maxOnScreen
  ) {
    const comment = S.queue[0];
    if (comment.command?.position) {
      S.queue.shift();
      spawnFixed(comment, comment.command.position, now);
      continue;
    }

    const layout = layoutFor(comment);
    const duration = scrollDurationFor(comment, layout.width);
    const lane = S.lanes.tryPlace(
      now,
      layout.width,
      duration,
      layout.span,
    );

    if (lane === null) {
      const policy = S.cfg.overlay.overflowPolicy;
      if (policy === "dropOldest") {
        const dropped = S.queue.shift();
        S.known.delete(dropped.id);
        S.droppedLocal += 1;
        continue;
      }
      if (policy === "burst") {
        S.queue.shift();
        S.tokens -= 1;
        spawnScroll(comment, S.active.size % S.lanes.laneCount, now, layout, duration);
        continue;
      }
      break;
    }

    S.queue.shift();
    S.tokens -= 1;
    spawnScroll(comment, lane, now, layout, duration);
  }
}

function spawnScroll(comment, lane, now, layout, duration) {
  const el = createCommentEl(comment, {
    fontSize: layout.sizePx,
    showAuthor: S.cfg.overlay.showAuthor,
    overlay: S.cfg.overlay,
    superchatScroll: Boolean(comment.superchat),
  });
  const y = S.laneOffset + S.lanes.yOf(lane);
  const velocity = (S.W + layout.width) / duration;
  S.active.set(comment.id, {
    comment,
    el,
    t: now,
    y,
    w: layout.width,
    v: velocity,
  });
  el.style.transform = `translate3d(${S.W}px, ${y}px, 0)`;
  root.appendChild(el);
}

function spawnFixed(comment, pos, now) {
  const fontSize = Math.max(20, S.cfg.overlay.baseSizeRatio * S.H);
  const el = createFixedEl(comment, fontSize, S.cfg.overlay);
  const height = fontSize * 1.35;
  const slot = S.fixed.place({
    id: comment.id,
    pos,
    now,
    duration: durationFor(comment),
    H: S.H,
    h: height,
    maxRows: 3,
  });
  if (!slot) {
    S.known.delete(comment.id);
    return;
  }

  for (const [id, item] of S.fixedActive) {
    if (id !== comment.id && item.pos === pos && item.y === slot.y) {
      item.el.remove();
      S.fixedActive.delete(id);
      S.known.delete(id);
    }
  }

  const until = now + durationFor(comment);
  el.style.top = `${slot.y}px`;
  el.style.left = "50%";
  el.style.transform = "translateX(-50%)";
  root.appendChild(el);
  S.fixedActive.set(comment.id, {
    el,
    pos,
    y: slot.y,
    h: slot.h,
    until,
    authorId: comment.author?.id,
  });
  rebuildFixedBands();
}

function spawnPins(now) {
  while (
    S.pinQueue.length
    && pinLayer.childElementCount < S.cfg.superchat.maxPins
  ) {
    const comment = S.pinQueue.shift();
    const el = createPinEl(comment);
    pinLayer.appendChild(el);
    S.pins.push({
      id: comment.id,
      el,
      until: now + pinDurationMs(comment.superchat, S.cfg.superchat),
      authorId: comment.author?.id,
    });
  }
}

function updatePositions(now) {
  for (const [id, comment] of S.active) {
    const x = S.W - comment.v * (now - comment.t);
    if (x < -comment.w) {
      comment.el.remove();
      S.active.delete(id);
      S.known.delete(id);
      continue;
    }
    comment.el.style.transform = `translate3d(${x.toFixed(1)}px, ${comment.y}px, 0)`;
  }
}

function reapTimed(now) {
  for (const pin of S.pins) {
    if (pin.until <= now) {
      pin.el.remove();
      S.pins = S.pins.filter((item) => item.id !== pin.id);
      S.known.delete(pin.id);
    }
  }
  let fixedChanged = false;
  for (const [id, fixed] of S.fixedActive) {
    if (fixed.until <= now) {
      fixed.el.remove();
      S.fixedActive.delete(id);
      S.fixed.remove(id);
      S.known.delete(id);
      fixedChanged = true;
    }
  }
  S.fixed.reap(now);
  if (fixedChanged) rebuildFixedBands();
}

function shiftAll(delta) {
  for (const comment of S.active.values()) comment.t += delta;
  for (const pin of S.pins) pin.until += delta;
  for (const fixed of S.fixedActive.values()) fixed.until += delta;
  S.lanes.shiftAll(delta);
  S.fixed.shiftAll(delta);
}

function clearOverlay() {
  root.replaceChildren();
  pinLayer.replaceChildren();
  S.active.clear();
  S.queue = [];
  S.pins = [];
  S.pinQueue = [];
  S.fixedActive.clear();
  S.known.clear();
  S.deletedIds.clear();
  S.deletedAuthors.clear();
  S.lanes.reset();
  S.fixed.reset();
  S.tokens = 1;
}

function fade(element) {
  element.classList.add("fade");
  setTimeout(() => {
    element.remove();
  }, 150);
}

function rebuildFixedBands() {
  S.lanes.clearBlockedBands();
  for (const fixed of S.fixedActive.values()) {
    S.lanes.blockBand(fixed.y - S.laneOffset, fixed.h, fixed.until);
  }
}

function removeDeleteTargets(targets) {
  const activeIds = new Set(targets.activeIds);
  for (const id of activeIds) {
    const active = S.active.get(id);
    if (active) {
      S.active.delete(id);
      fade(active.el);
    }
  }

  const pinIds = new Set(targets.pinIds);
  for (const pin of S.pins) {
    if (pinIds.has(pin.id)) fade(pin.el);
  }
  if (pinIds.size > 0) S.pins = S.pins.filter((pin) => !pinIds.has(pin.id));

  const fixedIds = new Set(targets.fixedIds);
  for (const id of fixedIds) {
    const fixed = S.fixedActive.get(id);
    if (fixed) fade(fixed.el);
    S.fixedActive.delete(id);
    S.fixed.remove(id);
  }

  const queueIds = new Set(targets.queueIds);
  if (queueIds.size > 0) {
    S.queue = S.queue.filter((comment) => !queueIds.has(comment.id));
  }
  const pinQueueIds = new Set(targets.pinQueueIds);
  if (pinQueueIds.size > 0) {
    S.pinQueue = S.pinQueue.filter((comment) => !pinQueueIds.has(comment.id));
  }

  for (const id of targets.allIds) {
    S.known.delete(id);
    rememberLimited(S.deletedIds, id);
  }
  if (fixedIds.size > 0) setTimeout(rebuildFixedBands, 160);
}

function deleteById(id) {
  removeDeleteTargets(collectDeleteTargets(S, { id }));
}

function deleteByAuthor(authorId) {
  const targets = collectDeleteTargets(S, { authorId });
  removeDeleteTargets(targets);
  rememberLimited(S.deletedAuthors, authorId);
}

function setPaused(on, now = performance.now()) {
  if (on === S.paused) return;
  if (on) {
    S.paused = true;
    S.pauseAt = now;
    document.body.dataset.paused = "true";
    return;
  }
  const delta = Math.max(0, now - S.pauseAt);
  shiftAll(delta);
  S.lastFrame = now;
  S.paused = false;
  delete document.body.dataset.paused;
}

function handleEvent(event) {
  if (!event || typeof event.type !== "string") return;
  if (event.type === "hello") {
    clearOverlay();
    for (const id of event.tombstones ?? []) rememberLimited(S.deletedIds, id);
    for (const authorId of event.bannedAuthors ?? []) {
      rememberLimited(S.deletedAuthors, authorId);
    }
    applyConfig(event.config ?? S.cfg);
    return;
  }
  if (event.type === "chat") enqueueComment(event);
  else if (event.type === "delete") deleteById(event.id);
  else if (event.type === "deleteAuthor") deleteByAuthor(event.authorId);
  else if (event.type === "config") applyConfig(event.config ?? {});
  else if (event.type === "clear") clearOverlay();
}

function connectWS() {
  const params = new URLSearchParams();
  if (preview) params.set("preview", "1");
  else if (query.get("token")) params.set("token", query.get("token"));
  const protocol = location.protocol === "https:" ? "wss" : "ws";
  const url = `${protocol}://${location.host}/ws?${params.toString()}`;

  try {
    S.ws = new WebSocket(url);
  } catch {
    scheduleReconnect();
    return;
  }

  S.ws.addEventListener("open", () => {
    S.wsRetry = 0;
    document.body.dataset.connected = "true";
  });
  S.ws.addEventListener("message", (message) => {
    try {
      handleEvent(JSON.parse(message.data));
    } catch (error) {
      recordError(error);
    }
  });
  S.ws.addEventListener("close", () => {
    document.body.dataset.connected = "false";
    scheduleReconnect();
  });
  S.ws.addEventListener("error", () => {
    S.ws?.close();
  });
}

function scheduleReconnect() {
  clearTimeout(S.wsTimer);
  const delay = Math.min(30000, 1000 * 2 ** S.wsRetry);
  S.wsRetry = Math.min(5, S.wsRetry + 1);
  S.wsTimer = setTimeout(connectWS, delay);
}

function sendClientStats() {
  if (!S.ws || S.ws.readyState !== WebSocket.OPEN) return;
  const displayDelayMs = S.lastReceivedAt
    ? Math.max(0, Date.now() - S.lastReceivedAt)
    : 0;
  S.ws.send(JSON.stringify({
    type: "clientStats",
    client: preview ? "preview" : "overlay",
    onScreen: S.active.size,
    queued: S.queue.length,
    droppedLocal: S.droppedLocal,
    displayDelayMs,
  }));
}

async function pollPauseState() {
  try {
    const response = await fetch("/api/status", { cache: "no-store" });
    if (!response.ok) return;
    const payload = await response.json();
    if (typeof payload.paused === "boolean") {
      setPaused(payload.paused);
    }
  } catch {
    // The WebSocket reconnect loop owns user-visible connection feedback.
  }
}

function recordError(error) {
  S.errors.push(String(error?.message || error));
  if (S.errors.length > 50) S.errors.shift();
  document.body.dataset.errors = String(S.errors.length);
}

function frame(now) {
  if (S.lastFrame === 0) S.lastFrame = now;
  const dt = now - S.lastFrame;
  S.lastFrame = now;

  if (dt >= 0 && dt > 1500 && !S.paused) {
    if (dt > 30000) clearOverlay();
    else shiftAll(dt);
  }

  if (!S.paused) {
    if (dt > 0) refillTokens(dt);
    drainQueue(now);
    updatePositions(now);
    reapTimed(now);
  }

  if (S.demo && !S.demoDone) {
    S.demoDone = S.demo.tick(now, enqueueComment);
  }

  requestAnimationFrame(frame);
}

async function runBenchmark() {
  clearOverlay();
  const now = performance.now();
  const sampleCount = 120;
  const fragment = document.createDocumentFragment();
  for (let i = 0; i < sampleCount; i++) {
    const el = document.createElement("div");
    el.className = "cmt";
    el.textContent = `benchmark ${i}`;
    el.style.fontSize = "45px";
    el.style.transform = `translate3d(${S.W}px, ${(i % 16) * 55}px, 0)`;
    fragment.appendChild(el);
    S.active.set(`bench:${i}`, {
      el,
      t: now,
      y: (i % 16) * 55,
      w: 260,
      v: 300,
      comment: { id: `bench:${i}` },
    });
  }
  root.appendChild(fragment);
  await new Promise((resolve) => requestAnimationFrame(resolve));

  const samples = [];
  for (let frameIndex = 0; frameIndex < 90; frameIndex++) {
    const started = performance.now();
    for (let repeat = 0; repeat < 100; repeat++) {
      updatePositions(now + ((frameIndex * 100 + repeat) % 80) * 16.67);
    }
    samples.push((performance.now() - started) / 100);
  }
  samples.sort((a, b) => a - b);
  const average = samples.reduce((sum, value) => sum + value, 0) / samples.length;
  const p95 = samples[Math.floor(samples.length * 0.95)];
  const result = {
    avgMs: Number(average.toFixed(3)),
    p95Ms: Number(p95.toFixed(3)),
    pass: p95 < 4,
  };
  clearOverlay();
  benchStatus.hidden = false;
  benchStatus.textContent = `120 comments: avg ${result.avgMs}ms, p95 ${result.p95Ms}ms`;
  document.body.dataset.benchMs = String(result.avgMs);
  document.body.dataset.benchP95Ms = String(result.p95Ms);
  document.body.dataset.benchPass = String(result.pass);
  window.__nicoflowBench = result;
}

async function init() {
  document.body.classList.toggle("preview", preview);
  applyConfig(DEFAULT_CONFIG);
  window.addEventListener("resize", geometry);
  window.addEventListener("error", (event) => recordError(event.error || event.message));
  window.addEventListener("unhandledrejection", (event) => recordError(event.reason));

  await ensureFonts({
    family: S.cfg.overlay.fontFamily.replace(/^"|"$/g, ""),
    weight: S.cfg.overlay.fontWeight,
    fontSize: S.cfg.overlay.baseSizeRatio * S.H,
  }, 2000);

  if (benchMode) {
    await runBenchmark();
    window.__nicoflowReady = true;
    document.body.dataset.ready = "true";
    return;
  }

  if (demoMode) {
    applyConfig({
      ...S.cfg,
      commands: { ...S.cfg.commands, enabled: true },
    });
    S.demo = new MockSource(buildDemoScript());
    S.demo.start(performance.now());
    document.body.dataset.demo = "true";
  } else {
    connectWS();
    S.controlTimer = setInterval(pollPauseState, 1000);
  }

  S.statsTimer = setInterval(sendClientStats, 1000);
  requestAnimationFrame(frame);
  window.__nicoflowReady = true;
  document.body.dataset.ready = "true";
}

window.__nicoflow = {
  clear: clearOverlay,
  emit: handleEvent,
  pause: () => setPaused(true),
  resume: () => setPaused(false),
  setPaused,
  state: S,
  simulateElapsed: (ms) => {
    S.lastFrame = performance.now() - ms;
  },
};

window.addEventListener("message", (event) => {
  if (event.source !== window.parent || !event.data) return;
  if (event.data.type === "config") applyConfig(event.data.config ?? {});
  else if (event.data.type === "chat") enqueueComment(event.data.comment);
  else if (event.data.type === "clear") clearOverlay();
  else if (event.data.type === "pause") setPaused(Boolean(event.data.paused));
});

init().catch(recordError);

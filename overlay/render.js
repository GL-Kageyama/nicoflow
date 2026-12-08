import { pinTextColor } from "./superchat.js";

const ALLOWED_EMOJI_HOSTS = [
  "ggpht.com",
  "gstatic.com",
  "googleusercontent.com",
  "ytimg.com",
  "youtube.com",
];

const NICO_COLORS = [
  "#ffffff",
  "#ff0000",
  "#ff8080",
  "#ffc000",
  "#ffff00",
  "#00ff00",
  "#00ffff",
  "#0000ff",
  "#c000ff",
  "#000000",
];

const EMOJI_GRAPHEME =
  /[\p{Emoji_Presentation}\p{Extended_Pictographic}\p{Regional_Indicator}\u20e3]/u;
const segmenter =
  typeof Intl !== "undefined" && typeof Intl.Segmenter === "function"
    ? new Intl.Segmenter("ja", { granularity: "grapheme" })
    : null;

export function isEmojiGrapheme(value) {
  return EMOJI_GRAPHEME.test(value);
}

export function splitEmojiText(value) {
  const chunks = [];
  const append = (text, emoji) => {
    if (!text) return;
    const previous = chunks[chunks.length - 1];
    if (previous?.emoji === emoji) {
      previous.text += text;
    } else {
      chunks.push({ text, emoji });
    }
  };

  if (!segmenter) {
    append(value, false);
    return chunks;
  }
  for (const { segment } of segmenter.segment(value)) {
    append(segment, isEmojiGrapheme(segment));
  }
  return chunks;
}

export function safeEmojiUrl(value) {
  try {
    const url = new URL(value);
    if (url.protocol !== "https:") return null;
    const allowed = ALLOWED_EMOJI_HOSTS.some(
      (host) => url.hostname === host || url.hostname.endsWith(`.${host}`),
    );
    return allowed ? url.href : null;
  } catch {
    return null;
  }
}

function hashText(value) {
  let hash = 2166136261;
  for (let i = 0; i < value.length; i++) {
    hash ^= value.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

export function colorOf(comment, overlay = {}) {
  if (comment.color) return comment.color;
  if (comment.superchat?.color) return "#ffffff";
  if (overlay.palette === "custom") return overlay.customColor || "#ffffff";
  if (overlay.palette === "nico") {
    return NICO_COLORS[hashText(comment.id) % NICO_COLORS.length];
  }
  return "#ffffff";
}

export function applyStyleVars(config, root = document.documentElement) {
  const overlay = config?.overlay ?? {};
  root.style.setProperty("--opacity", String(overlay.opacity ?? 1));
  root.style.setProperty("--stroke", `${overlay.strokeWidth ?? 0.05}em`);
  root.style.setProperty("--font-family", overlay.fontFamily ?? '"M PLUS 1p"');
  root.style.setProperty("--font-weight", String(overlay.fontWeight ?? 700));
}

function appendRuns(el, runs) {
  for (const run of runs ?? []) {
    if (run.type === "text" && run.text) {
      for (const chunk of splitEmojiText(run.text)) {
        if (chunk.emoji) {
          const native = document.createElement("span");
          native.className = "emoji-native";
          native.textContent = chunk.text;
          el.appendChild(native);
        } else {
          el.appendChild(document.createTextNode(chunk.text));
        }
      }
      continue;
    }
    const label = run.label || ":emoji:";
    const safeUrl = safeEmojiUrl(run.url);
    if (!safeUrl) {
      const fallback = document.createElement("span");
      fallback.className = isEmojiGrapheme(label)
        ? "emoji-native"
        : "emoji-fb";
      fallback.textContent = label;
      el.appendChild(fallback);
      continue;
    }
    const img = document.createElement("img");
    img.className = "emoji";
    img.alt = label;
    img.width = 1;
    img.height = 1;
    img.src = safeUrl;
    img.addEventListener("error", () => {
      const fallback = document.createElement("span");
      fallback.className = isEmojiGrapheme(label)
        ? "emoji-native"
        : "emoji-fb";
      fallback.textContent = label;
      img.replaceWith(fallback);
    }, { once: true });
    el.appendChild(img);
  }
}

function authorText(name) {
  const chars = Array.from(name || "匿名");
  return chars.length > 16 ? `${chars.slice(0, 16).join("")}…` : chars.join("");
}

export function createCommentEl(comment, {
  fontSize = 45,
  showAuthor = "none",
  overlay = {},
  superchatScroll = false,
} = {}) {
  const el = document.createElement("div");
  el.className = superchatScroll ? "cmt superchat-scroll" : "cmt";
  el.style.fontSize = `${fontSize}px`;
  el.style.color = colorOf(comment, overlay);
  el.dataset.id = comment.id;
  el.dataset.author = comment.author?.id ?? "";
  if (superchatScroll && comment.superchat) {
    const tierColor = comment.superchat.color || "#1565c0";
    el.style.setProperty("--tier-color", tierColor);
    el.style.setProperty("--tier-foreground", pinTextColor(tierColor));
  }

  if (showAuthor === "prefix") {
    const author = document.createElement("span");
    author.className = "cmt-author";
    author.textContent = `${authorText(comment.author?.name)}: `;
    el.appendChild(author);
  }

  appendRuns(el, comment.runs);

  if (showAuthor === "inline") {
    const author = document.createElement("span");
    author.className = "cmt-author";
    author.textContent = ` (${authorText(comment.author?.name)})`;
    el.appendChild(author);
  }

  return el;
}

export function createFixedEl(comment, fontSize, overlay) {
  const card = document.createElement("div");
  card.className = "cmt fixed";
  card.style.fontSize = `${fontSize}px`;
  card.style.color = colorOf(comment, overlay);
  card.dataset.id = comment.id;
  card.dataset.author = comment.author?.id ?? "";
  appendRuns(card, comment.runs);
  return card;
}

export function createPinEl(comment) {
  const card = document.createElement("div");
  card.className = "superchat";
  card.dataset.id = comment.id;
  card.dataset.author = comment.author?.id ?? "";
  const tierColor = comment.superchat?.color || "#1565c0";
  card.style.setProperty("--tier-color", tierColor);
  card.style.setProperty("--tier-foreground", pinTextColor(tierColor));

  const header = document.createElement("div");
  header.className = "superchat-header";

  const author = document.createElement("span");
  author.className = "superchat-author";
  author.textContent = authorText(comment.author?.name);

  const amount = document.createElement("span");
  amount.className = "superchat-amount";
  amount.textContent = comment.superchat?.amountText || "";

  header.append(author, amount);
  const body = document.createElement("div");
  body.className = "superchat-body";
  appendRuns(body, comment.runs);
  card.append(header, body);
  return card;
}

export function createTestComment(text, id = `demo:${Date.now()}`) {
  return {
    type: "chat",
    id,
    receivedAt: Date.now(),
    author: {
      id: "demo:author",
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
  };
}

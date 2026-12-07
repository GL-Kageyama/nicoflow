export const TIER_BY_COLOR = {
  "#1565c0": 1,
  "#00b8d4": 2,
  "#00c853": 3,
  "#ffd600": 4,
  "#ff6d00": 5,
  "#d500f9": 6,
  "#e62117": 7,
};

const SCROLL_HORIZONTAL_PADDING_EM = 0.56;

export function tierForColor(color) {
  const normalized = typeof color === "string" ? color.trim().toLowerCase() : "";
  return TIER_BY_COLOR[normalized] ?? 2;
}

export function pinDurationMs(superchat, config = {}) {
  const tier = tierForColor(superchat?.color);
  const maxPinMs = Number(config.maxPinMs) || 60000;
  return Math.min(6000 + (tier - 1) * 4000, maxPinMs);
}

export function pinTextColor(color) {
  const normalized = typeof color === "string" ? color.trim() : "";
  const match = /^#([0-9a-f]{6})$/i.exec(normalized);
  if (!match) return "#ffffff";
  const value = Number.parseInt(match[1], 16);
  const red = (value >> 16) & 0xff;
  const green = (value >> 8) & 0xff;
  const blue = value & 0xff;
  const luminance = (0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255;
  return luminance > 0.62 ? "#101014" : "#ffffff";
}

export function scrollDecorationWidth(fontSize, comment, mode) {
  if (!comment?.superchat || mode !== "scroll") return 0;
  const width = Math.max(0, Number(fontSize) || 0) * SCROLL_HORIZONTAL_PADDING_EM;
  return Math.round(width * 1000) / 1000;
}

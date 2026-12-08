export const LONG_COMMENT_REFERENCE_RATIO = 0.32;

function positive(value, fallback) {
  return Number.isFinite(value) && value > 0 ? value : fallback;
}

/**
 * Extend scroll time for long comments so their pixels-per-second speed
 * does not exceed the configured speed of a reference-width comment.
 */
export function scrollDurationMs({
  viewportWidth,
  contentWidth,
  baseDurationMs,
  overrideDurationMs = null,
  referenceWidthRatio = LONG_COMMENT_REFERENCE_RATIO,
}) {
  if (Number.isFinite(overrideDurationMs) && overrideDurationMs > 0) {
    return overrideDurationMs;
  }

  const viewport = positive(viewportWidth, 1920);
  const base = positive(baseDurationMs, 6000);
  const width = Math.max(0, Number.isFinite(contentWidth) ? contentWidth : 0);
  const ratio = Math.min(
    0.95,
    Math.max(
      0,
      Number.isFinite(referenceWidthRatio)
        ? referenceWidthRatio
        : LONG_COMMENT_REFERENCE_RATIO,
    ),
  );
  const referenceDistance = viewport * (1 + ratio);
  const travelDistance = viewport + width;

  return Math.round(base * Math.max(1, travelDistance / referenceDistance));
}

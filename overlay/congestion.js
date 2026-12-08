export const CONGESTION_MIN_SCALE = 0.8;
export const CONGESTION_ONSET_DEPTH = 3;
export const CONGESTION_FULL_DEPTH = 20;

function positive(value, fallback) {
  return Number.isFinite(value) && value > 0 ? value : fallback;
}

function depth(value, fallback) {
  return Math.max(0, Math.floor(Number.isFinite(value) ? value : fallback));
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/**
 * Gradually shorten scrolling under queue pressure. Explicit per-comment
 * durations remain exact overrides so commands stay predictable.
 */
export function congestionDurationMs({
  durationMs,
  queueDepth,
  backlogMax = 50,
  minScale = CONGESTION_MIN_SCALE,
  onsetDepth = CONGESTION_ONSET_DEPTH,
  fullDepth = CONGESTION_FULL_DEPTH,
  overrideDurationMs = null,
}) {
  if (Number.isFinite(overrideDurationMs) && overrideDurationMs > 0) {
    return Math.round(overrideDurationMs);
  }

  const duration = positive(durationMs, 6000);
  const queue = depth(queueDepth, 0);
  const backlog = Math.max(1, depth(backlogMax, 50));
  const floorScale = clamp(
    Number.isFinite(minScale) ? minScale : CONGESTION_MIN_SCALE,
    0.5,
    1,
  );
  const onset = Math.min(backlog, depth(onsetDepth, CONGESTION_ONSET_DEPTH));
  const full = Math.max(
    onset + 1,
    Math.min(backlog, depth(fullDepth, CONGESTION_FULL_DEPTH)),
  );

  if (queue <= onset || full <= onset) return Math.round(duration);

  const progress = clamp((queue - onset) / (full - onset), 0, 1);
  const eased = progress * progress * (3 - 2 * progress);
  const scale = 1 - (1 - floorScale) * eased;
  return Math.round(duration * scale);
}

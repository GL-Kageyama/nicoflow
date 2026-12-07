export const DEFAULT_GAP = 24;

/**
 * Return the minimum time before another comment may follow prev.
 * @param {{w:number,d:number}} prev
 * @param {{w:number,d:number}} next
 * @param {number} W
 * @param {number} gap
 */
export function clearanceMs(prev, next, W, gap = DEFAULT_GAP) {
  const a = (prev.d * prev.w) / (W + prev.w);
  const b = prev.d - (W * next.d) / (W + next.w);
  return Math.max(a, b) + (gap * next.d) / (W + next.w);
}

export class LaneAllocator {
  #W = 1920;
  #lineHeight = 53;
  #gap = DEFAULT_GAP;
  #lanes = [];

  constructor({ width, lineHeight, laneCount, gap } = {}) {
    this.configure({ width, lineHeight, laneCount, gap });
  }

  configure({ width, lineHeight, laneCount, gap } = {}) {
    if (width !== undefined) {
      if (!(width > 0)) throw new RangeError("width must be positive");
      this.#W = width;
    }
    if (lineHeight !== undefined) {
      if (!(lineHeight > 0)) throw new RangeError("lineHeight must be positive");
      this.#lineHeight = lineHeight;
    }
    if (gap !== undefined) {
      if (!(gap >= 0)) throw new RangeError("gap must be non-negative");
      this.#gap = gap;
    }
    if (laneCount !== undefined) {
      if (!Number.isInteger(laneCount) || laneCount < 1) {
        throw new RangeError("laneCount must be a positive integer");
      }
      const old = this.#lanes;
      this.#lanes = Array.from(
        { length: laneCount },
        (_, i) => old[i] ?? { last: null, blockedUntil: 0 },
      );
    } else if (this.#lanes.length === 0) {
      this.#lanes = [{ last: null, blockedUntil: 0 }];
    }
  }

  get width() {
    return this.#W;
  }

  get lineHeight() {
    return this.#lineHeight;
  }

  get laneCount() {
    return this.#lanes.length;
  }

  yOf(lane) {
    return lane * this.#lineHeight;
  }

  /**
   * Find and reserve a contiguous span of lanes.
   * @returns {number|null}
   */
  tryPlace(now, w, d, span = 1) {
    if (!Number.isFinite(now) || !Number.isFinite(w) || !Number.isFinite(d)) {
      return null;
    }
    const safeSpan = Math.max(1, Math.floor(span));
    const safeWidth = Math.max(1, w);
    const safeDuration = Math.max(1, d);

    outer: for (let i = 0; i + safeSpan <= this.#lanes.length; i++) {
      for (let k = 0; k < safeSpan; k++) {
        const lane = this.#lanes[i + k];
        if (now < lane.blockedUntil) continue outer;
        const last = lane.last;
        if (
          last
          && now < last.t
            + clearanceMs(last, { w: safeWidth, d: safeDuration }, this.#W, this.#gap)
        ) {
          continue outer;
        }
      }
      for (let k = 0; k < safeSpan; k++) {
        this.#lanes[i + k].last = { t: now, w: safeWidth, d: safeDuration };
      }
      return i;
    }
    return null;
  }

  blockBand(topPx, heightPx, untilMs) {
    const from = Math.floor(topPx / this.#lineHeight);
    const to = Math.min(
      this.#lanes.length,
      Math.ceil((topPx + Math.max(0, heightPx)) / this.#lineHeight),
    );
    for (let i = Math.max(0, from); i < to; i++) {
      const lane = this.#lanes[i];
      lane.blockedUntil = Math.max(lane.blockedUntil, untilMs);
    }
  }

  clearBlockedBands() {
    for (const lane of this.#lanes) lane.blockedUntil = 0;
  }

  shiftAll(deltaMs) {
    if (!Number.isFinite(deltaMs)) return;
    for (const lane of this.#lanes) {
      if (lane.last) lane.last.t += deltaMs;
      if (lane.blockedUntil > 0) lane.blockedUntil += deltaMs;
    }
  }

  reset() {
    for (const lane of this.#lanes) {
      lane.last = null;
      lane.blockedUntil = 0;
    }
  }
}

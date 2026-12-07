export class FixedManager {
  constructor() {
    this.items = [];
  }

  /**
   * Reserve a fixed-comment slot.
   * @returns {{y:number,h:number}|null}
   */
  place({ id, pos, now, duration, H, h, maxRows = 3 }) {
    this.reap(now);
    const rowHeight = Math.max(1, h);

    for (let row = 0; row < maxRows; row++) {
      let y;
      if (pos === "ue") y = row * rowHeight;
      else if (pos === "shita") y = H - (row + 1) * rowHeight;
      else y = Math.floor((H - rowHeight) / 2);

      const occupied = this.items.some(
        (item) => item.pos === pos && item.y === y && item.until > now,
      );
      if (!occupied) {
        this.items.push({ id, pos, y, h: rowHeight, until: now + duration });
        return { y, h: rowHeight };
      }
      if (pos === "naka") break;
    }

    const oldest = this.items
      .filter((item) => item.pos === pos)
      .sort((a, b) => a.until - b.until)[0];
    if (!oldest) return null;
    oldest.id = id;
    oldest.until = now + duration;
    oldest.h = rowHeight;
    return { y: oldest.y, h: rowHeight };
  }

  reap(now) {
    this.items = this.items.filter((item) => item.until > now);
  }

  remove(id) {
    this.items = this.items.filter((item) => item.id !== id);
  }

  shiftAll(delta) {
    if (!Number.isFinite(delta)) return;
    for (const item of this.items) item.until += delta;
  }

  reset() {
    this.items = [];
  }
}

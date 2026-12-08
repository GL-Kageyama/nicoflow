let context2d = null;
const cache = new Map();
const CACHE_MAX = 500;

const DEFAULT_FONT = {
  family: "M PLUS 1p",
  weight: 700,
  fontSize: 45,
};

export async function ensureFonts(style = {}, timeoutMs = 2000) {
  if (typeof document === "undefined" || !document.fonts) return;
  const font = { ...DEFAULT_FONT, ...style };
  let timer;
  const timeout = new Promise((resolve) => {
    timer = setTimeout(resolve, Math.max(0, timeoutMs));
  });
  try {
    await Promise.race([
      document.fonts.ready.then(() =>
        document.fonts.load(
          `${font.weight} ${font.fontSize}px "${font.family}"`,
        ),
      ),
      timeout,
    ]);
  } catch {
    // A missing bundled font falls back to the declared font stack.
  } finally {
    clearTimeout(timer);
  }
}

function context() {
  if (context2d) return context2d;
  if (typeof document === "undefined") return null;
  context2d = document.createElement("canvas").getContext("2d");
  return context2d;
}

export function runsKey(runs) {
  return runs
    .map((run) => (run.type === "text" ? `t:${run.text}` : "e"))
    .join("|");
}

/**
 * Measure runs. The optional measurer exists so the width algorithm can be
 * tested without a browser canvas.
 */
export function measureRuns(
  runs,
  {
    fontSize,
    family = DEFAULT_FONT.family,
    weight = DEFAULT_FONT.weight,
    letterSpacing = 0,
  },
  measureText = null,
) {
  const key = `${fontSize}|${weight}|${family}|${letterSpacing}|${runsKey(runs)}`;
  const hit = cache.get(key);
  if (hit !== undefined) return hit;

  const safeSize = Number.isFinite(fontSize) && fontSize > 0 ? fontSize : 1;
  const spacing = Number.isFinite(letterSpacing) ? letterSpacing : 0;
  let width = 0;
  let chars = 0;

  if (!measureText) {
    const ctx = context();
    if (!ctx) return 0;
    ctx.font = `${weight} ${safeSize}px "${family}"`;
    measureText = (text) => ctx.measureText(text).width;
  }

  for (const run of runs) {
    if (run.type === "emoji") {
      width += safeSize;
      chars += 1;
    } else {
      width += measureText(run.text);
      chars += run.text.length;
    }
  }
  width += spacing * Math.max(0, chars - 1);

  if (cache.size >= CACHE_MAX) {
    cache.delete(cache.keys().next().value);
  }
  cache.set(key, width);
  return width;
}

export function clearMeasureCache() {
  cache.clear();
}

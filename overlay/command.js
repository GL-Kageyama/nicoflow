const COLORS = new Set([
  "red",
  "blue",
  "green",
  "yellow",
  "purple",
  "cyan",
  "white",
  "black",
]);

const COMMANDS = new Set([
  "big",
  "small",
  "ue",
  "shita",
  "naka",
  "@",
  "color",
  ...COLORS,
]);

function emptySpec() {
  return {
    size: null,
    position: null,
    color: null,
    durationMs: null,
  };
}

/**
 * Parse supported leading command tokens without removing unknown ones.
 * @returns {{spec:object,text:string}}
 */
export function parse(text, config = {}) {
  const spec = emptySpec();
  if (!config.enabled) return { spec, text };

  const prefix = config.prefix || "/";
  const allow = new Set(config.allow ?? [...COMMANDS]);
  let rest = text;
  let consumed = false;

  while (rest.startsWith(prefix)) {
    const tokenMatch = rest.match(/^\/([^\s]+)(?:\s+|$)/);
    if (!tokenMatch) break;
    const raw = tokenMatch[1];
    const token = raw.toLowerCase();
    if (!COMMANDS.has(token) || !allow.has(token)) break;

    let length = tokenMatch[0].length;
    if (token === "@") break;
    if (token === "color") {
      const colorMatch = rest.slice(length).match(/^(#[0-9a-fA-F]{6})\s+/);
      if (!colorMatch) break;
      spec.color = colorMatch[1].toLowerCase();
      length += colorMatch[0].length;
    } else if (token === "big") {
      spec.size = "big";
    } else if (token === "small") {
      spec.size = "small";
    } else if (token === "ue" || token === "shita" || token === "naka") {
      spec.position = token;
    } else if (COLORS.has(token)) {
      spec.color = token;
    }

    rest = rest.slice(length);
    consumed = true;
  }

  if (rest.startsWith(prefix)) {
    const durationMatch = rest.match(/^\/@(\d+)(?:\s+|$)/);
    if (durationMatch && allow.has("@")) {
      const seconds = Number(durationMatch[1]);
      if (seconds >= 1 && seconds <= 60) {
        spec.durationMs = seconds * 1000;
        rest = rest.slice(durationMatch[0].length);
        consumed = true;
      }
    }
  }

  return { spec, text: consumed ? rest : text };
}

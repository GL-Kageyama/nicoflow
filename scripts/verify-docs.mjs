import {
  existsSync,
  readFileSync,
  readdirSync,
  statSync,
} from "node:fs";
import { dirname, extname, join, resolve } from "node:path";

const root = resolve(process.argv[2] ?? ".");
const skippedDirectories = new Set([".git", "node_modules", "target"]);
const secretPatterns = [
  ["private-key", /-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/g],
  ["aws-access-key", /\bAKIA[0-9A-Z]{16}\b/g],
  ["google-api-key", /\bAIza[0-9A-Za-z_-]{35}\b/g],
  ["github-token", /\bgh[pousr]_[A-Za-z0-9]{36}\b/g],
  ["slack-token", /\bxox[baprs]-[A-Za-z0-9-]{20,}\b/g],
  ["openai-key", /\bsk-[A-Za-z0-9]{32,}\b/g],
  [
    "discord-webhook",
    /https:\/\/discord(?:app)?\.com\/api\/webhooks\/\d+\/[A-Za-z0-9_-]+/g,
  ],
  [
    "long-secret-assignment",
    /\b(?:stream[_ -]?key|password|secret|token)\s*[:=]\s*["'`]([A-Za-z0-9_-]{32,})["'`]/gi,
  ],
];

function walkFiles(directory, files = []) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    if (skippedDirectories.has(entry.name)) {
      continue;
    }
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      walkFiles(path, files);
    } else if (entry.isFile()) {
      files.push(path);
    }
  }
  return files;
}

function relativeTarget(rawTarget) {
  let target = rawTarget.trim();
  if (target.startsWith("<") && target.includes(">")) {
    target = target.slice(1, target.indexOf(">"));
  } else {
    target = target.split(/\s+/)[0];
  }
  if (
    !target ||
    target.startsWith("#") ||
    /^(?:https?:|mailto:|app:|data:)/i.test(target)
  ) {
    return null;
  }
  target = target.replace(/[?#].*$/, "");
  try {
    return decodeURIComponent(target);
  } catch {
    return target;
  }
}

function checkMarkdownLinks(file, failures) {
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  let fenced = false;
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (/^\s*```/.test(line)) {
      fenced = !fenced;
      continue;
    }
    if (fenced) {
      continue;
    }
    const links = /!?\[[^\]]*\]\(([^)\n]+)\)/g;
    let match;
    while ((match = links.exec(line))) {
      const target = relativeTarget(match[1]);
      if (!target) {
        continue;
      }
      const resolved = resolve(dirname(file), target);
      if (!existsSync(resolved)) {
        failures.push(`${file}:${index + 1} missing relative link ${target}`);
      }
    }
  }
}

function checkSecrets(file, text, failures) {
  for (const [kind, pattern] of secretPatterns) {
    pattern.lastIndex = 0;
    let match;
    while ((match = pattern.exec(text))) {
      const line = text.slice(0, match.index).split(/\r?\n/).length;
      failures.push(`${file}:${line} secret sentinel ${kind}`);
    }
  }
}

const files = walkFiles(root);
const failures = [];
let markdownCount = 0;

for (const file of files) {
  const stats = statSync(file);
  if (stats.size > 2_000_000) {
    continue;
  }
  const text = readFileSync(file, "utf8");
  if (text.includes("\0")) {
    continue;
  }
  if (extname(file) === ".md") {
    markdownCount += 1;
    checkMarkdownLinks(file, failures);
  }
  checkSecrets(file, text, failures);
}

if (failures.length > 0) {
  console.error(failures.join("\n"));
  process.exit(1);
}

console.log(
  `verified ${markdownCount} markdown files: links exist, secret sentinels clear`,
);

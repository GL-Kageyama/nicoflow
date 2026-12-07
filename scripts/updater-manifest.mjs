import {
  mkdirSync,
  readFileSync,
  readdirSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

function walkFiles(directory) {
  const files = [];
  for (const entry of readdirSync(directory)) {
    const path = join(directory, entry);
    const stats = statSync(path);
    if (stats.isDirectory()) {
      files.push(...walkFiles(path));
    } else if (stats.isFile()) {
      files.push(path);
    }
  }
  return files;
}

function signatureFor(artifactPath) {
  return readFileSync(`${artifactPath}.sig`, "utf8").trim();
}

function assetUrl(baseUrl, artifactPath) {
  const base = baseUrl.endsWith("/") ? baseUrl : `${baseUrl}/`;
  return new URL(encodeURIComponent(basename(artifactPath)), base).toString();
}

export function discoverUpdaterArtifacts(directory) {
  const files = walkFiles(resolve(directory));
  const mac = files.find((path) => path.endsWith(".app.tar.gz"));
  const windows = files.find(
    (path) => path.endsWith(".exe") && path.includes("setup"),
  );

  if (!mac) {
    throw new Error("macOS updater archive (*.app.tar.gz) was not found");
  }
  if (!windows) {
    throw new Error("Windows NSIS setup executable was not found");
  }

  for (const artifact of [mac, windows]) {
    try {
      signatureFor(artifact);
    } catch {
      throw new Error(`updater signature was not found for ${basename(artifact)}`);
    }
  }

  return { mac, windows };
}

export function buildManifest({
  version,
  notes,
  baseUrl,
  artifacts,
  publishedAt = new Date(),
}) {
  if (!/^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`invalid release version: ${version}`);
  }

  const macEntry = {
    signature: signatureFor(artifacts.mac),
    url: assetUrl(baseUrl, artifacts.mac),
  };
  const windowsEntry = {
    signature: signatureFor(artifacts.windows),
    url: assetUrl(baseUrl, artifacts.windows),
  };

  return {
    version,
    notes: notes.trim(),
    pub_date: publishedAt.toISOString(),
    platforms: {
      "darwin-aarch64": macEntry,
      "darwin-x86_64": macEntry,
      "windows-x86_64": windowsEntry,
    },
  };
}

function parseArguments(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 2) {
    const key = argv[index];
    const value = argv[index + 1];
    if (!key?.startsWith("--") || value === undefined) {
      throw new Error(`invalid argument: ${key ?? "<missing>"}`);
    }
    options[key.slice(2)] = value;
  }
  return options;
}

function main() {
  const options = parseArguments(process.argv.slice(2));
  for (const required of ["version", "base-url", "download-dir", "output"]) {
    if (!options[required]) {
      throw new Error(`missing --${required}`);
    }
  }

  const artifacts = discoverUpdaterArtifacts(options["download-dir"]);
  const manifest = buildManifest({
    version: options.version,
    notes: options.notes ?? "",
    baseUrl: options["base-url"],
    artifacts,
  });

  mkdirSync(dirname(resolve(options.output)), { recursive: true });
  writeFileSync(options.output, `${JSON.stringify(manifest, null, 2)}\n`);
  process.stdout.write(`${resolve(options.output)}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main();
}

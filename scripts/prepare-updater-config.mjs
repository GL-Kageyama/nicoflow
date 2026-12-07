import { writeFileSync } from "node:fs";

const [outputPath, rawEndpoint, rawPubkey] = process.argv.slice(2);

if (!outputPath || !rawEndpoint || !rawPubkey) {
  throw new Error(
    "usage: node scripts/prepare-updater-config.mjs <output> <endpoint> <pubkey>",
  );
}

const endpoint = new URL(rawEndpoint.trim());
const pubkey = rawPubkey.trim();

if (endpoint.protocol !== "https:") {
  throw new Error("NICOFLOW_UPDATER_ENDPOINT must use HTTPS");
}
if (endpoint.username || endpoint.password) {
  throw new Error("NICOFLOW_UPDATER_ENDPOINT must not contain credentials");
}
if (!pubkey) {
  throw new Error("NICOFLOW_UPDATER_PUBKEY must not be empty");
}

const config = {
  bundle: {
    createUpdaterArtifacts: true,
  },
  plugins: {
    updater: {
      endpoints: [endpoint.toString()],
      pubkey,
      requireSignedVersion: true,
      windows: {
        installMode: "passive",
      },
    },
  },
};

writeFileSync(outputPath, `${JSON.stringify(config, null, 2)}\n`, {
  mode: 0o600,
});

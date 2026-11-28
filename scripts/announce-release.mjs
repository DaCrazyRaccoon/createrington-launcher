import { readFileSync, statSync } from "node:fs";

import { PLATFORMS, appUrl } from "./app.mjs";

const NOTES_FILES = {
  staging: "release-notes/testers.json",
  production: "release-notes/players.json",
};
const NOTES_MAX_LENGTH = 10_000;
const SIGNATURE_SUFFIX = ".sig";
const TIMEOUT_MS = 30_000;
const USAGE = [
  "usage: node scripts/announce-release.mjs check <channel> <version>",
  `       node scripts/announce-release.mjs publish <channel> <version> <platform: ${PLATFORMS.join(" | ")}> <download url> <signature file, next to the file it signs>`,
  "       node scripts/announce-release.mjs available <channel> <version>...",
].join("\n");

function fail(message) {
  console.error(`Announcement failed: ${message}`);
  process.exit(1);
}

function readNotes(channel, version) {
  const path = NOTES_FILES[channel];
  let entry;
  try {
    const entries = JSON.parse(
      readFileSync(new URL(`../${path}`, import.meta.url), "utf8"),
    );
    entry = Array.isArray(entries) ? entries[0] : undefined;
  } catch (error) {
    fail(`${path} could not be read: ${error.message}`);
  }
  if (entry?.version !== version) {
    fail(
      `the top entry of ${path} is for version ${JSON.stringify(entry?.version)}, expected ${JSON.stringify(version)}`,
    );
  }

  const isText = (value) => typeof value === "string" && value.length > 0;
  const changes = entry.changes ?? [];
  if (
    !isText(entry.summary) ||
    !Array.isArray(changes) ||
    !changes.every((change) =>
      [change?.type, change?.title, change?.description].every(isText),
    )
  ) {
    fail(
      `the top entry of ${path} needs a summary, and a type, title and description for every change`,
    );
  }

  const notes = [
    entry.summary,
    ...changes.map(
      (change) =>
        `${change.type[0].toUpperCase()}${change.type.slice(1)}: ${change.title}\n${change.description}`,
    ),
  ].join("\n\n");
  if (notes.length > NOTES_MAX_LENGTH) {
    fail(
      `the notes for ${version} in ${path} are ${notes.length} characters long as sent to the app, which accepts at most ${NOTES_MAX_LENGTH}`,
    );
  }

  return {
    notes,
    structuredNotes: {
      summary: entry.summary,
      changes: changes.map(({ type, title, description }) => ({
        type,
        title,
        description,
      })),
    },
  };
}

async function send(method, path, body) {
  const url = appUrl(`/api/launcher/releases${path}`);
  const token = process.env.LAUNCHER_PUBLISH_TOKEN;
  if (!url) fail("LAUNCHER_PUBLISH_URL is not set");
  if (!token) fail("LAUNCHER_PUBLISH_TOKEN is not set");

  try {
    const response = await fetch(url, {
      method,
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    return { status: response.status, text: await response.text() };
  } catch (error) {
    fail(
      `${url} did not answer (${error.cause?.code ?? error.name}). The job container has to reach the app's port on the server, see "Server prerequisite" in Createrington/app#1511`,
    );
  }
}

const post = (body) => send("POST", "", body);

const [command, channel, version, platform, downloadUrl, signatureFile] =
  process.argv.slice(2);

if (!NOTES_FILES[channel] || !version) fail(USAGE);

if (command === "available") {
  const versions = [...new Set(process.argv.slice(4))];
  const { status, text } = await send("PUT", "/available", {
    channel,
    versions,
  });
  if (status !== 200) fail(`the app answered HTTP ${status}: ${text}`);
  let pruned;
  try {
    pruned = JSON.parse(text).data?.pruned ?? [];
  } catch {
    fail(`the app answered HTTP 200 without JSON: ${text}`);
  }
  console.log(
    `The app knows ${versions.join(", ")} remain on ${channel}` +
      (pruned.length
        ? ` and stopped offering ${pruned.map((release) => `${release.version} (${release.platform})`).join(", ")}`
        : ", nothing to stop offering"),
  );
  process.exit(0);
}

const { notes, structuredNotes } = readNotes(channel, version);

if (command === "check") {
  const { status, text } = await post({});
  if (status === 401) fail("the app refused LAUNCHER_PUBLISH_TOKEN");
  if (status === 404) {
    fail(
      "the app has no publish route. LAUNCHER_PUBLISH_TOKEN_HASH is not set there, or the call went through its public address",
    );
  }
  if (status !== 400) fail(`the app answered HTTP ${status}: ${text}`);
  console.log(
    `The app accepts the publish token and the notes for ${version} are in place`,
  );
} else if (command === "publish") {
  if (
    !PLATFORMS.includes(platform) ||
    !downloadUrl ||
    !signatureFile?.endsWith(SIGNATURE_SUFFIX)
  ) {
    fail(USAGE);
  }
  const file = signatureFile.slice(0, -SIGNATURE_SUFFIX.length);
  const { status, text } = await post({
    channel,
    version,
    platform,
    url: downloadUrl,
    size: statSync(file).size,
    signature: readFileSync(signatureFile, "utf8").trim(),
    notes,
    structuredNotes,
    pubDate: new Date().toISOString(),
  });
  if (status !== 201) fail(`the app answered HTTP ${status}: ${text}`);
  console.log(
    `Announced ${version} for ${platform} on ${channel}. It is pending until it is released in the owner section of the app`,
  );
} else {
  fail(USAGE);
}

// Prints the version the app currently offers testers on each platform, one
// per line, so the prune never deletes a version that is still being served.
// Asks the update check of the app at LAUNCHER_PUBLISH_URL as a launcher on
// version 0.0.0 would. Fails when the app does not answer, so a prune without
// this knowledge never runs.
//
// usage: node scripts/released-versions.mjs <channel> <version>
const PLATFORMS = ["windows-x86_64", "linux-x86_64"];
const TIMEOUT_MS = 30_000;

function fail(message) {
  console.error(`::error::${message}`);
  process.exit(1);
}

const [channel, version] = process.argv.slice(2);
if (!channel || !version) {
  fail("usage: node scripts/released-versions.mjs <channel> <version>");
}
const base = process.env.LAUNCHER_PUBLISH_URL;
if (!base) fail("LAUNCHER_PUBLISH_URL is not set");

const released = new Set();
for (const platform of PLATFORMS) {
  const url = `${base.replace(/\/+$/, "")}/api/launcher/updates/${platform}/0.0.0`;
  let response;
  try {
    response = await fetch(url, {
      headers: { "X-Launcher-Version": version },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch (error) {
    fail(`${url} did not answer (${error.cause?.code ?? error.name})`);
  }
  if (response.status === 204) continue;
  if (!response.ok) {
    fail(`${url} answered HTTP ${response.status}: ${await response.text()}`);
  }
  const offered = (await response.json()).version;
  if (typeof offered !== "string" || !offered) {
    fail(`${url} answered without a version`);
  }
  released.add(offered);
}
console.log([...released].join("\n"));

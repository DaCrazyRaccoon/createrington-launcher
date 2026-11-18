// Fails when the Infisical CLI binary is not the one Infisical released.
// @infisical/cli downloads that binary from GitHub in its preinstall script,
// so the lockfile pins the npm package but not the program it fetches, and
// that program is handed the Infisical credentials. Runs after every install.
//
// A new @infisical/cli version needs its hashes here: download each
// cli_<version>_<os>_<arch> archive from the GitHub release, check it against
// the release's checksums.txt (checksums-darwin.txt for macOS), and add the
// SHA-256 of the binary inside.

import { createHash } from "node:crypto";
import { createReadStream, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { pipeline } from "node:stream/promises";

const require = createRequire(import.meta.url);

const BINARIES = {
  "0.43.137": {
    "darwin-arm64":
      "fa7b82ee85024462662b68c50bab08caf9c4461421af57ab19694fa734da7f4c",
    "darwin-x64":
      "f0bcef3691aa2136db6130755b04cd9ed0923c4abbf7f8b39a8ded324fb19daa",
    "linux-arm64":
      "fdbd00cb75832b496fa55b01c3b71ae2dadbca50d8421f099ee77c3b0bc2cbf8",
    "linux-x64":
      "d25a8eea9590ae8004cacbbc66fe5d69a5dedaf9d0d84bbb983e3fe153f7ecba",
    "win32-arm64":
      "51d3fa8dbdaf5f1d687d9c450615942ffdb6d24b3fe2e4ba98e5ac44bc1efc24",
    "win32-x64":
      "f14f5f78e23e3764bfdb7f287cbe7dcdb297a1f8a21d9863851bde56eed17fd2",
  },
};

function packageDirOf() {
  try {
    return dirname(require.resolve("@infisical/cli/package.json"));
  } catch {
    return null;
  }
}

async function sha256Of(file) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(file), hash);
  return hash.digest("hex");
}

function fail(message) {
  console.error(`check-infisical: ${message}`);
  process.exit(1);
}

const packageDir = packageDirOf();
if (packageDir === null) process.exit(0);

const { version } = require("@infisical/cli/package.json");
const platform = `${process.platform}-${process.arch}`;
const expected = BINARIES[version]?.[platform];
if (expected === undefined) {
  fail(
    `no known hash for @infisical/cli ${version} on ${platform}. Add it to scripts/check-infisical.mjs as its header describes.`,
  );
}

const binary = join(
  packageDir,
  "bin",
  process.platform === "win32" ? "infisical.exe" : "infisical",
);
if (!existsSync(binary)) fail(`${binary} is missing`);

const actual = await sha256Of(binary);
if (actual !== expected) {
  fail(
    `${binary} has the SHA-256 ${actual}, but Infisical released ${expected} for ${version} on ${platform}. Do not run it: delete node_modules, reinstall, and find out why it differs.`,
  );
}

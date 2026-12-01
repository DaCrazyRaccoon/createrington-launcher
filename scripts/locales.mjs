import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const catalogue = fileURLToPath(
  new URL("../src/locales/en.po", import.meta.url),
);
const check = process.argv.includes("--check");

function kept() {
  try {
    return readFileSync(catalogue, "utf8");
  } catch {
    return null;
  }
}

const before = kept();
const result = spawnSync(
  process.execPath,
  ["node_modules/@lingui/cli/dist/lingui.js", "extract", "--clean"],
  { cwd: root, stdio: check ? "pipe" : "inherit", encoding: "utf8" },
);
if (result.status !== 0) {
  if (check) console.error(result.stdout, result.stderr);
  process.exit(result.status ?? 1);
}

if (check && kept() !== before) {
  if (before !== null) writeFileSync(catalogue, before);
  console.error(
    "src/locales/en.po is stale: run pnpm locales and commit the result",
  );
  process.exit(1);
}

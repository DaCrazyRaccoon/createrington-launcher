import { readdirSync, statSync } from "node:fs";

const BUDGETS = {
  js: 1_000_000,
  css: 140_000,
};

const assets = new URL("../dist/assets/", import.meta.url);

let files;
try {
  files = readdirSync(assets);
} catch {
  console.error(
    "Bundle size check failed: dist/assets is missing, run pnpm build:web first",
  );
  process.exit(1);
}

const totals = Object.fromEntries(
  Object.keys(BUDGETS).map((kind) => [kind, 0]),
);
for (const file of files) {
  const kind = file.split(".").pop();
  if (kind in totals) totals[kind] += statSync(new URL(file, assets)).size;
}

const kb = (bytes) => `${(bytes / 1000).toFixed(1)} kB`;
const problems = [];

for (const [kind, budget] of Object.entries(BUDGETS)) {
  console.log(`${kind}: ${kb(totals[kind])} of ${kb(budget)}`);
  if (totals[kind] > budget) {
    problems.push(
      `${kind} is ${kb(totals[kind])}, over its budget of ${kb(budget)}`,
    );
  }
}

if (problems.length > 0) {
  console.error("Bundle size check failed:");
  for (const problem of problems) console.error(`  ${problem}`);
  process.exit(1);
}

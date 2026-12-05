import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import process from "node:process";

const BUDGETS = {
  entry: 1_000_000,
  chunk: 400_000,
  css: 140_000,
};

const WITHOUT_TRANSLATE_WINDOW = "--without-translate-window";
const TRANSLATE_TRACES = ["createrington-translate", "translate_open"];

const dist = new URL("../dist/", import.meta.url);
const assets = new URL("assets/", dist);

let files;
let page;
try {
  files = readdirSync(assets);
  page = readFileSync(new URL("index.html", dist), "utf8");
} catch {
  console.error(
    "Bundle size check failed: dist is missing, run pnpm build:web first",
  );
  process.exit(1);
}

const entry = page.match(/src="\/assets\/([^"]+\.js)"/)?.[1];
if (!entry) {
  console.error("Bundle size check failed: index.html names no entry script");
  process.exit(1);
}

const sizeOf = (file) => statSync(new URL(file, assets)).size;
const kb = (bytes) => `${(bytes / 1000).toFixed(1)} kB`;
const problems = [];

function check(label, size, kind) {
  const budget = BUDGETS[kind];
  console.log(`${label}: ${kb(size)} of ${kb(budget)}`);
  if (size > budget) {
    problems.push(`${label} is ${kb(size)}, over its budget of ${kb(budget)}`);
  }
}

check(`entry ${entry}`, sizeOf(entry), "entry");
for (const file of files) {
  if (file.endsWith(".js") && file !== entry) {
    check(`chunk ${file}`, sizeOf(file), "chunk");
  }
}
check(
  "css",
  files
    .filter((file) => file.endsWith(".css"))
    .reduce((total, file) => total + sizeOf(file), 0),
  "css",
);

if (process.argv.includes(WITHOUT_TRANSLATE_WINDOW)) {
  const traces = files.filter(
    (file) =>
      file === "translate" ||
      (file.endsWith(".js") &&
        TRANSLATE_TRACES.some((trace) =>
          readFileSync(new URL(file, assets), "utf8").includes(trace),
        )),
  );
  if (existsSync(new URL("translate.html", dist)))
    traces.push("translate.html");
  console.log(`translate window: in ${traces.length} files`);
  for (const trace of traces) {
    problems.push(`${trace} holds the translate window in a production build`);
  }
}

if (problems.length > 0) {
  console.error("Bundle size check failed:");
  for (const problem of problems) console.error(`  ${problem}`);
  process.exit(1);
}

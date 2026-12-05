import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { formatter } from "@lingui/format-po";
import { problemsOf } from "./locale-problems.mjs";

// Extracts the texts of the window into src/locales: en.po is the English as
// the source has it, every other .po holds the same texts with what people
// translated, and progress.json how far each language is. With --check
// nothing is left changed and a stale file fails. With --translations nothing
// is extracted or written and only the translations are read: that needs two
// packages and not the whole install.

const root = fileURLToPath(new URL("..", import.meta.url));
const folder = join(root, "src", "locales");
const progressFile = join(folder, "progress.json");
const SOURCE = "en";
const check = process.argv.includes("--check");
const translationsOnly = process.argv.includes("--translations");
const po = formatter({ lineNumbers: false });

function kept() {
  const files = readdirSync(folder).filter(
    (name) => name.endsWith(".po") || name === "progress.json",
  );
  return new Map(
    files.map((name) => [name, readFileSync(join(folder, name), "utf8")]),
  );
}

async function read(name) {
  const locale = name.slice(0, -".po".length);
  const catalogue = await po.parse(readFileSync(join(folder, name), "utf8"), {
    locale,
    sourceLocale: SOURCE,
    filename: join(folder, name),
  });
  return { locale, entries: Object.values(catalogue) };
}

const before = kept();
if (!translationsOnly) {
  const extracted = spawnSync(
    process.execPath,
    ["node_modules/@lingui/cli/dist/lingui.js", "extract", "--clean"],
    { cwd: root, stdio: check ? "pipe" : "inherit", encoding: "utf8" },
  );
  if (extracted.status !== 0) {
    if (check) console.error(extracted.stdout, extracted.stderr);
    process.exit(extracted.status ?? 1);
  }
}

const problems = [];
const progress = {};
const translations = readdirSync(folder)
  .filter((name) => name.endsWith(".po") && name !== `${SOURCE}.po`)
  .sort();
for (const name of translations) {
  const { locale, entries } = await read(name);
  const translated = entries.filter((entry) => entry.translation);
  progress[locale] =
    entries.length === 0
      ? 0
      : Math.floor((translated.length * 100) / entries.length);
  for (const entry of translated) {
    for (const problem of problemsOf(entry.message, entry.translation)) {
      problems.push(`${name}: "${entry.message}": ${problem}`);
    }
  }
}
if (!translationsOnly) {
  writeFileSync(progressFile, `${JSON.stringify(progress, null, 2)}\n`);
}

const after = kept();
const stale = [...new Set([...before.keys(), ...after.keys()])].filter(
  (name) => before.get(name) !== after.get(name),
);
if (check) {
  for (const [name, text] of before) writeFileSync(join(folder, name), text);
  if (stale.length > 0) {
    problems.push(
      `stale in src/locales: ${stale.sort().join(", ")}. Run pnpm locales and commit the result`,
    );
  }
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
if (translationsOnly) {
  console.log(`${translations.length} translations read, no problem found.`);
}

// Fails on an em dash, which the readme keeps out of code, comments, UI copy,
// release notes and commit messages. Without arguments it reads every tracked
// file under the folders below (what CI runs); with `--message <file>` it reads
// a commit message (what the commit-msg hook runs), skipping git's own
// `#` lines.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const FOLDERS = [
  "src",
  "src-tauri",
  "crates",
  "xtask",
  "scripts",
  "eslint",
  "release-notes",
];

const EM_DASH = new RegExp(String.fromCodePoint(0x2014));

function hitsIn(text, skip = () => false) {
  return text
    .split("\n")
    .map((line, index) => ({ line, number: index + 1 }))
    .filter(({ line }) => !skip(line) && EM_DASH.test(line));
}

function checkMessage(path) {
  const hits = hitsIn(readFileSync(path, "utf8"), (line) =>
    line.startsWith("#"),
  );
  if (hits.length === 0) return true;
  console.error(
    "The commit message has an em dash. Use a comma, a colon, parentheses or a hyphen:",
  );
  for (const { line, number } of hits) console.error(`  ${number}: ${line}`);
  return false;
}

function checkFiles() {
  const files = execFileSync("git", ["ls-files", "-z", "--", ...FOLDERS], {
    encoding: "utf8",
  })
    .split("\0")
    .filter(Boolean);
  let found = 0;
  for (const file of files) {
    const bytes = readFileSync(file);
    if (bytes.includes(0)) continue;
    for (const { line, number } of hitsIn(bytes.toString("utf8"))) {
      console.error(`${file}:${number}: ${line.trim()}`);
      found++;
    }
  }
  if (found === 0) {
    console.log(`No em dash in ${files.length} files.`);
    return true;
  }
  console.error(
    `\n${found} lines with an em dash. Use a comma, a colon, parentheses or a hyphen.`,
  );
  return false;
}

const at = process.argv.indexOf("--message");
const ok = at === -1 ? checkFiles() : checkMessage(process.argv[at + 1]);
process.exit(ok ? 0 : 1);

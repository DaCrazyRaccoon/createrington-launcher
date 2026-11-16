// Fails on a file longer than its kind allows, tests left out. A file in
// OVER_TODAY may stay over until the issue next to it lands, and fails once it
// is back under, so the entry is deleted with the fix.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const KINDS = [
  {
    name: "Rust production file",
    limit: 1000,
    paths: ["crates/*.rs", "src-tauri/*.rs", "xtask/*.rs"],
    test: /(^|\/)tests?(\.rs$|\/)/,
  },
  {
    name: "src/lib file",
    limit: 600,
    paths: ["src/lib/*.ts", "src/lib/*.tsx"],
    test: /^src\/lib\/generated\/|\.test\.tsx?$/,
  },
  {
    name: "component",
    limit: 400,
    paths: ["src/*.tsx", ":!src/lib", ":!src/test"],
    test: /\.test\.tsx$/,
  },
];

const OVER_TODAY = {
  "crates/schematics/src/structure.rs": "#633",
  "src/components/ui/data-table-rows.tsx": "#660",
};

const problems = [];
let read = 0;
for (const { name, limit, paths, test } of KINDS) {
  const files = execFileSync("git", ["ls-files", "-z", "--", ...paths], {
    encoding: "utf8",
  })
    .split("\0")
    .filter((file) => file && !test.test(file));
  for (const file of files) {
    read++;
    const lines = readFileSync(file, "utf8").split("\n").length - 1;
    const until = OVER_TODAY[file];
    if (lines > limit && !until)
      problems.push(`${file}: ${lines} lines, a ${name} stays at ${limit}`);
    if (lines <= limit && until)
      problems.push(
        `${file}: ${lines} lines, under ${limit} again: delete its OVER_TODAY entry (${until})`,
      );
  }
}

if (problems.length > 0) {
  for (const problem of problems) console.error(problem);
  process.exit(1);
}
console.log(`${read} files within their size.`);

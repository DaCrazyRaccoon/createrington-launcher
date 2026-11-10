// Fails on a comment in a stylesheet under src: the readme allows no comments in
// UI code, and launcher/no-comments only sees TypeScript. Quoted strings are
// skipped, so a "/*" inside a url or a content value is not a comment.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

function commentLines(text) {
  const lines = [];
  let line = 1;
  let quote = null;
  for (let i = 0; i < text.length; i++) {
    const char = text[i];
    if (char === "\n") line++;
    if (quote) {
      if (char === "\\") i++;
      else if (char === quote) quote = null;
      continue;
    }
    if (char === '"' || char === "'") {
      quote = char;
      continue;
    }
    if (char === "/" && text[i + 1] === "*") {
      lines.push(line);
      const end = text.indexOf("*/", i + 2);
      const stop = end === -1 ? text.length : end + 2;
      for (let j = i; j < stop; j++) if (text[j] === "\n") line++;
      i = stop - 1;
    }
  }
  return lines;
}

const files = execFileSync("git", ["ls-files", "-z", "--", "src/*.css"], {
  encoding: "utf8",
})
  .split("\0")
  .filter(Boolean);

let found = 0;
for (const file of files) {
  for (const line of commentLines(readFileSync(file, "utf8"))) {
    console.error(`${file}:${line}: comment in a stylesheet`);
    found++;
  }
}

if (found === 0) {
  console.log(`No comment in ${files.length} stylesheets under src.`);
} else {
  console.error(
    `\n${found} comments in stylesheets. UI code carries none (readme, Contributing): fold what matters into a class or variable name and delete the rest.`,
  );
  process.exit(1);
}

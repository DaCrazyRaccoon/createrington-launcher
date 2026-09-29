// After a release: pulls staging and dev, merges staging into dev, and pushes
// dev. Refuses when tracked files have uncommitted changes. Leaves you on dev.
import { execFileSync } from "node:child_process";

function git(args) {
  return execFileSync("git", args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  }).trim();
}

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(args, message) {
  try {
    const output = git(args);
    if (output) console.log(output);
  } catch {
    fail(`${message}, see git's message above.`);
  }
}

const dirty = git(["status", "--porcelain", "--untracked-files=no"]);
if (dirty) fail(`Commit or stash your changes first:\n${dirty}`);

run(["fetch", "--prune"], "Could not fetch");
for (const branch of ["staging", "dev"]) {
  run(["checkout", branch], `Could not check out ${branch}`);
  run(["pull", "--ff-only"], `Could not fast-forward ${branch}`);
}
run(
  ["merge", "--no-edit", "staging"],
  "Could not merge staging into dev. Resolve the conflicts, commit, then run: git push",
);
run(["push", "origin", "dev"], "Could not push dev");

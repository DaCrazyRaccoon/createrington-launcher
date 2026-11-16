// Fails on a commit subject that is not `type(scope): description` as
// the readme sets it: one of four types, a known scope or none, a description
// that starts in lowercase and ends without a period. With `--message <file>`
// it reads one commit message (what the commit-msg hook runs); with
// `--range <from>..<to>` it reads every commit in the range but merges (what CI
// runs over a pull request). Subjects git writes itself are let through.

import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";

const TYPES = ["feat", "fix", "chore", "refactor"];
const SCOPES = new Set([
  "ui",
  "shell",
  "core",
  "ci",
  "scripts",
  "xtask",
  ...readdirSync(new URL("../crates", import.meta.url)),
]);
const SUBJECT = /^([a-z]+)(?:\(([^)]*)\))?: (.*)$/;
const WRITTEN_BY_GIT = /^(Merge |Revert "|fixup! |squash! |amend! )/;

function problemOf(subject) {
  if (WRITTEN_BY_GIT.test(subject)) return null;
  const parts = subject.match(SUBJECT);
  if (!parts) return "is not `type(scope): description`";
  const [, type, scope, description] = parts;
  if (!TYPES.includes(type))
    return `has the type "${type}", not one of ${TYPES.join(", ")}`;
  if (scope !== undefined && !SCOPES.has(scope))
    return `has the scope "${scope}", not one of ${[...SCOPES].join(", ")}`;
  if (description.trim() === "") return "has no description";
  if (/^\p{Lu}/u.test(description))
    return "starts its description with a capital letter";
  if (description.endsWith(".")) return "ends with a period";
  return null;
}

function subjectOf(message) {
  return (
    message
      .split("\n")
      .find((line) => !line.startsWith("#") && line.trim() !== "")
      ?.trim() ?? ""
  );
}

function subjectsIn(range) {
  return execFileSync(
    "git",
    ["log", "--no-merges", "--format=%h %s", range, "--"],
    { encoding: "utf8" },
  )
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const at = line.indexOf(" ");
      return { commit: line.slice(0, at), subject: line.slice(at + 1) };
    });
}

function report(found) {
  for (const { commit, subject, problem } of found)
    console.error(`${commit ? `${commit} ` : ""}"${subject}" ${problem}`);
  console.error(
    "\nA commit subject is `type(scope): description`, for example `fix(install): keep the pack zip after a repair`.",
  );
}

const messageAt = process.argv.indexOf("--message");
const rangeAt = process.argv.indexOf("--range");
const commits =
  messageAt !== -1
    ? [
        {
          subject: subjectOf(readFileSync(process.argv[messageAt + 1], "utf8")),
        },
      ]
    : rangeAt !== -1
      ? subjectsIn(process.argv[rangeAt + 1])
      : null;

if (commits === null) {
  console.error(
    "Usage: check-commit-subjects.mjs --message <file> | --range <from>..<to>",
  );
  process.exit(2);
}

const found = commits
  .map((commit) => ({ ...commit, problem: problemOf(commit.subject) }))
  .filter(({ problem }) => problem !== null);

if (found.length > 0) {
  report(found);
  process.exit(1);
}
if (rangeAt !== -1) console.log(`${commits.length} commit subjects in order.`);

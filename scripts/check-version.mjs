import { readFileSync } from "node:fs";

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

const found = [];

found.push(["package.json", JSON.parse(read("package.json")).version]);

const workspace = read("Cargo.toml").match(
  /\[workspace\.package\][^[]*?^version\s*=\s*"([^"]+)"/ms,
);
found.push(["Cargo.toml [workspace.package]", workspace?.[1]]);

const tauri = JSON.parse(read("src-tauri/tauri.conf.json")).version;
if (typeof tauri === "string" && !tauri.endsWith(".json")) {
  found.push(["src-tauri/tauri.conf.json", tauri]);
}

const members = read("Cargo.lock")
  .replace(/\r\n/g, "\n")
  .split("\n\n")
  .filter(
    (block) => block.includes("[[package]]") && !block.includes("\nsource = "),
  );
for (const block of members) {
  const name = block.match(/^name = "([^"]+)"/m)?.[1];
  const version = block.match(/^version = "([^"]+)"/m)?.[1];
  found.push([`Cargo.lock ${name}`, version]);
}

const expected = found[0][1];
const semver = /^\d+\.\d+\.\d+$/;
const problems = [];

if (!semver.test(expected ?? "")) {
  problems.push(
    `package.json version ${JSON.stringify(expected)} is not plain X.Y.Z`,
  );
}
for (const [where, version] of found) {
  if (version !== expected) {
    problems.push(
      `${where} has ${JSON.stringify(version)}, expected ${JSON.stringify(expected)}`,
    );
  }
}
if (members.length === 0) {
  problems.push("no workspace members found in Cargo.lock");
}

if (problems.length > 0) {
  console.error("Version check failed:");
  for (const problem of problems) console.error(`  ${problem}`);
  process.exit(1);
}

console.log(expected);

import { spawnSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";

const root = fileURLToPath(new URL("..", import.meta.url));
const committed = join(root, "src", "lib", "generated");
const check = process.argv.includes("--check");

function generate(into) {
  const result = spawnSync(
    "cargo",
    [
      "test",
      "--workspace",
      "--features",
      "createrington-launcher/bindings",
      "export_bindings_",
    ],
    {
      cwd: root,
      stdio: "inherit",
      env: {
        ...process.env,
        TS_RS_EXPORT_DIR: into,
        TS_RS_LARGE_INT: "number",
      },
    },
  );
  return result.status ?? 1;
}

async function format(dir) {
  for (const name of readdirSync(dir)) {
    const file = join(dir, name);
    const destination = join(committed, name);
    const config = await prettier.resolveConfig(destination);
    const formatted = await prettier.format(readFileSync(file, "utf8"), {
      ...config,
      filepath: destination,
    });
    writeFileSync(file, formatted);
  }
}

function filesOf(dir) {
  try {
    return readdirSync(dir).sort();
  } catch {
    return [];
  }
}

function textOf(dir, name) {
  return readFileSync(join(dir, name), "utf8").replace(/\r\n/g, "\n");
}

function differences(fresh) {
  const problems = [];
  const before = filesOf(committed);
  const after = filesOf(fresh);
  for (const name of after) {
    if (!before.includes(name)) {
      problems.push(`${name} is new`);
    } else if (textOf(fresh, name) !== textOf(committed, name)) {
      problems.push(`${name} changed`);
    }
  }
  for (const name of before) {
    if (!after.includes(name)) problems.push(`${name} is no longer generated`);
  }
  return problems;
}

function sync(fresh) {
  mkdirSync(committed, { recursive: true });
  const before = filesOf(committed);
  const after = filesOf(fresh);
  let written = 0;
  let removed = 0;
  for (const name of after) {
    const same =
      before.includes(name) && textOf(fresh, name) === textOf(committed, name);
    if (same) continue;
    cpSync(join(fresh, name), join(committed, name));
    written += 1;
  }
  for (const name of before) {
    if (after.includes(name)) continue;
    rmSync(join(committed, name));
    removed += 1;
  }
  return { written, removed };
}

async function run(scratch) {
  const status = generate(scratch);
  if (status !== 0) return status;
  await format(scratch);
  if (!check) {
    const { written, removed } = sync(scratch);
    console.log(
      `Wrote ${written} and removed ${removed} of ${filesOf(scratch).length} files in src/lib/generated`,
    );
    return 0;
  }
  const problems = differences(scratch);
  if (problems.length > 0) {
    console.error(
      "The generated TypeScript types are stale, run pnpm bindings:",
    );
    for (const problem of problems) console.error(`  ${problem}`);
    return 1;
  }
  console.log("The generated TypeScript types are up to date");
  return 0;
}

const scratch = mkdtempSync(join(tmpdir(), "launcher-bindings-"));
try {
  process.exitCode = await run(scratch);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

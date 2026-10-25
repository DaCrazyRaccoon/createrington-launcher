import { spawnSync } from "node:child_process";
import {
  cpSync,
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
  if (result.status !== 0) process.exit(result.status ?? 1);
}

async function format(dir) {
  for (const name of readdirSync(dir)) {
    const file = join(dir, name);
    const config = await prettier.resolveConfig(file);
    const formatted = await prettier.format(readFileSync(file, "utf8"), {
      ...config,
      filepath: file,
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

const scratch = mkdtempSync(join(tmpdir(), "launcher-bindings-"));
try {
  generate(scratch);
  await format(scratch);
  if (check) {
    const problems = differences(scratch);
    if (problems.length > 0) {
      console.error(
        "The generated TypeScript types are stale, run pnpm bindings:",
      );
      for (const problem of problems) console.error(`  ${problem}`);
      process.exit(1);
    }
    console.log("The generated TypeScript types are up to date");
  } else {
    rmSync(committed, { recursive: true, force: true });
    cpSync(scratch, committed, { recursive: true });
    console.log(
      `Wrote ${filesOf(committed).length} files to src/lib/generated`,
    );
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

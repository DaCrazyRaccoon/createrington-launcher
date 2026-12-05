import { execFileSync, spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

// Measures a built launcher: how long a start takes, how much memory it holds,
// and how long a section of the open instance takes to show and to filter.
// It starts the launcher with the WebView's debugging port open and reads the
// timings from the page.

const DEFAULT_EXE = join("target", "perf", "createrington-launcher.exe");
const FOLDERS = {
  production: "com.createrington.launcher",
  staging: "com.createrington.launcher.staging",
  dev: "com.createrington.launcher.dev",
};
const SECTIONS = 'nav[aria-label="Sections of this instance"]';
const MAIN_RENDERED = "main-rendered";
const START_LIMIT = 120_000;
const LINE_LIMIT = 15_000;

const { values: options } = parseArgs({
  options: {
    exe: { type: "string", default: DEFAULT_EXE },
    runs: { type: "string", default: "5" },
    port: { type: "string", default: "9555" },
    idle: { type: "string", default: "0" },
    page: { type: "string", multiple: true, default: [] },
    filter: { type: "string", default: "" },
    help: { type: "boolean", default: false },
  },
});

if (options.help) {
  console.log(`pnpm perf [options]

  --exe <path>      the launcher to measure (default ${DEFAULT_EXE})
  --runs <n>        how many starts to time (default 5)
  --idle <minutes>  leave the last start open this long, then read its memory (default 0: skip)
  --page <label>    after the last start, open this section of the shown instance and time it;
                    repeat the option for more sections (Contents, Screenshots, ...)
  --filter <text>   after each section opens, type this into its search field and time it
  --port <n>        the debugging port to use (default 9555)

Close every launcher of the same channel first: a second one hands over to the open window and exits.`);
  process.exit(0);
}

const exe = resolve(options.exe);
const runs = Number(options.runs);
const port = Number(options.port);
const idleMinutes = Number(options.idle);

if (process.platform !== "win32") {
  fail("only Windows is supported: the script talks to WebView2");
}
if (!existsSync(exe)) {
  fail(
    `there is no launcher at ${exe}: build one with pnpm build:perf or pass --exe`,
  );
}
if (!Number.isInteger(runs) || runs < 1) fail("--runs takes a whole number");
if (!Number.isFinite(idleMinutes) || idleMinutes < 0) {
  fail("--idle takes minutes");
}

function fail(message) {
  console.error(`perf: ${message}`);
  process.exit(1);
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const now = () => performance.timeOrigin + performance.now();

async function until(limit, what, probe) {
  const deadline = Date.now() + limit;
  for (;;) {
    const found = await probe();
    if (found !== undefined && found !== null) return found;
    if (Date.now() > deadline) throw new Error(`timed out waiting for ${what}`);
    await sleep(25);
  }
}

class Page {
  static async of(port, gone) {
    const address = await until(
      START_LIMIT,
      "the launcher's page",
      async () => {
        if (gone()) {
          throw new Error(
            "the launcher exited at once: another launcher of this channel is open, close it first",
          );
        }
        try {
          const listed = await fetch(`http://127.0.0.1:${port}/json/list`);
          const targets = await listed.json();
          return targets.find((target) => target.type === "page")
            ?.webSocketDebuggerUrl;
        } catch {
          return undefined;
        }
      },
    );
    const socket = new WebSocket(address);
    await new Promise((opened, refused) => {
      socket.addEventListener("open", opened, { once: true });
      socket.addEventListener("error", refused, { once: true });
    });
    return new Page(socket);
  }

  constructor(socket) {
    this.socket = socket;
    this.sent = 0;
    this.waiting = new Map();
    socket.addEventListener("message", (event) => {
      const answer = JSON.parse(event.data);
      const settle = this.waiting.get(answer.id);
      if (!settle) return;
      this.waiting.delete(answer.id);
      settle(answer);
    });
  }

  async evaluate(expression) {
    const id = ++this.sent;
    const answered = new Promise((settle) => this.waiting.set(id, settle));
    this.socket.send(
      JSON.stringify({
        id,
        method: "Runtime.evaluate",
        params: { expression, awaitPromise: true, returnByValue: true },
      }),
    );
    const answer = await answered;
    const thrown = answer.error ?? answer.result?.exceptionDetails;
    if (thrown) {
      throw new Error(
        thrown.exception?.description ?? thrown.message ?? thrown.text,
      );
    }
    return answer.result.result.value;
  }

  call(fn, ...args) {
    const passed = args.map((arg) => JSON.stringify(arg)).join(", ");
    return this.evaluate(`(${fn})(${passed})`);
  }

  close() {
    this.socket.close();
  }
}

function paintOf() {
  const paint = performance
    .getEntriesByType("paint")
    .find((entry) => entry.name === "first-contentful-paint");
  return paint ? performance.timeOrigin + paint.startTime : null;
}

function markOf(name) {
  const mark = performance.getEntriesByName(name)[0];
  return mark ? performance.timeOrigin + mark.startTime : null;
}

function infoOf() {
  return window.__TAURI_INTERNALS__.invoke("launcher_info");
}

function changeAndSettle(sections, label, text) {
  const QUIET = 500;
  const LIMIT = 60_000;
  let act;
  if (label !== null) {
    const named = (button) =>
      button.getAttribute("aria-label") === label ||
      button.textContent.trim() === label;
    const button = [...document.querySelectorAll(`${sections} button`)].find(
      named,
    );
    if (!button) return { missing: `no section named ${label}` };
    act = () => button.click();
  } else {
    const field = [...document.querySelectorAll("main input")].find(
      (input) => !input.disabled && input.offsetParent !== null,
    );
    if (!field) return { missing: "no search field on this page" };
    // React puts a setter of its own on the field and ignores an input event for a value set through it.
    const set = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    ).set;
    act = () => {
      set.call(field, text);
      field.dispatchEvent(new Event("input", { bubbles: true }));
    };
  }
  return new Promise((done) => {
    const start = performance.now();
    let last = start;
    let blocked = 0;
    const tasks = new PerformanceObserver((list) => {
      for (const task of list.getEntries()) blocked += task.duration;
    });
    tasks.observe({ type: "longtask" });
    const changes = new MutationObserver(() => {
      last = performance.now();
    });
    changes.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true,
    });
    act();
    const check = () => {
      const at = performance.now();
      if (at - last < QUIET && at - start < LIMIT) {
        setTimeout(check, 50);
        return;
      }
      for (const task of tasks.takeRecords()) blocked += task.duration;
      tasks.disconnect();
      changes.disconnect();
      done({
        settled: Math.round(last - start),
        blocked: Math.round(blocked),
        elements: document.querySelectorAll("main *").length,
      });
    };
    setTimeout(check, 50);
  });
}

function processes() {
  const listed = execFileSync(
    "powershell.exe",
    [
      "-NoProfile",
      "-Command",
      "Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,WorkingSetSize,PrivatePageCount | ConvertTo-Json -Compress",
    ],
    { encoding: "utf8", maxBuffer: 64_000_000 },
  );
  return JSON.parse(listed).map((entry) => ({
    id: entry.ProcessId,
    parent: entry.ParentProcessId,
    resident: Number(entry.WorkingSetSize),
    own: Number(entry.PrivatePageCount),
  }));
}

function memoryOf(root) {
  const all = processes();
  const family = new Set([root]);
  for (let grew = true; grew;) {
    grew = false;
    for (const entry of all) {
      if (family.has(entry.parent) && !family.has(entry.id)) {
        family.add(entry.id);
        grew = true;
      }
    }
  }
  const mine = all.filter((entry) => family.has(entry.id));
  const sum = (entries, field) =>
    entries.reduce((total, entry) => total + entry[field], 0);
  const shell = mine.filter((entry) => entry.id === root);
  const webview = mine.filter((entry) => entry.id !== root);
  return {
    processes: mine.length,
    shell: { resident: sum(shell, "resident"), own: sum(shell, "own") },
    webview: { resident: sum(webview, "resident"), own: sum(webview, "own") },
  };
}

function logOf(channel) {
  return join(
    process.env.LOCALAPPDATA ?? "",
    FOLDERS[channel],
    "logs",
    "launcher.log",
  );
}

function linesOf(path) {
  try {
    return readFileSync(path, "utf8").split("\n");
  } catch {
    return [];
  }
}

function numbersOf(line) {
  const number = (pattern) => {
    const found = line.match(pattern);
    return found ? Number(found[1]) : null;
  };
  return {
    window: number(/window shown after (\d+) ms/),
    session: number(
      /(?:session restored|nobody signed in|session not restored) after (\d+) ms/,
    ),
    instances: number(/first instance list after (\d+) ms/),
  };
}

async function start() {
  const logged = Object.fromEntries(
    Object.keys(FOLDERS).map((channel) => [
      channel,
      linesOf(logOf(channel)).length,
    ]),
  );
  const began = now();
  const child = spawn(exe, [], {
    stdio: "ignore",
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
  });
  let gone = false;
  child.once("exit", () => {
    gone = true;
  });
  const page = await Page.of(port, () => gone);
  return { began, logged, child, page, gone: () => gone };
}

async function stop(run) {
  run.page.close();
  if (run.gone()) return;
  const exited = new Promise((done) => run.child.once("exit", done));
  run.child.kill();
  await exited;
  await sleep(1500);
}

async function timeStart(run) {
  const { began, logged, page } = run;
  const frame = await until(START_LIMIT, "the first frame", () =>
    page.call(paintOf),
  );
  const info = await page.call(infoOf);
  const log = info.channel in FOLDERS ? logOf(info.channel) : null;
  const main = await until(START_LIMIT, "the main screen", () =>
    page.call(markOf, MAIN_RENDERED),
  ).catch(() => null);
  let line = null;
  if (log) {
    const before = logged[info.channel];
    line = await until(LINE_LIMIT, "the startup line", () => {
      const lines = linesOf(log);
      return lines
        .slice(lines.length < before ? 0 : before)
        .find((entry) => entry.includes("] startup: "));
    }).catch(() => null);
  }
  return {
    info,
    frame: Math.round(frame - began),
    main: main === null ? null : Math.round(main - began),
    shell: line ? numbersOf(line) : null,
  };
}

const median = (values) => {
  const sorted = values.filter((value) => value !== null).sort((a, b) => a - b);
  if (sorted.length === 0) return null;
  const middle = sorted.length >> 1;
  return sorted.length % 2
    ? sorted[middle]
    : Math.round((sorted[middle - 1] + sorted[middle]) / 2);
};
const ms = (value) => (value === null ? "n/a" : `${value} ms`);
const mb = (bytes) =>
  bytes === null ? "n/a" : `${(bytes / 1_048_576).toFixed(0)} MB`;

function printMemory(label, memory) {
  console.log(
    `| ${label} | ${mb(memory.shell.resident)} | ${mb(memory.shell.own)} | ${mb(memory.webview.resident)} | ${mb(memory.webview.own)} | ${memory.processes} |`,
  );
}

async function main() {
  const starts = [];
  let open = null;
  for (let index = 0; index < runs; index += 1) {
    const run = await start();
    try {
      starts.push(await timeStart(run));
    } catch (error) {
      await stop(run);
      throw error;
    }
    if (index === runs - 1) open = run;
    else await stop(run);
  }

  const { info } = starts[0];
  console.log(`\nLauncher ${info.version} (${info.channel}), ${exe}\n`);
  console.log(
    "| Start | First frame | Main screen | Window shown | Session restored | First instance list |",
  );
  console.log("| --- | --- | --- | --- | --- | --- |");
  const row = (label, of) =>
    console.log(
      `| ${label} | ${ms(of("frame"))} | ${ms(of("main"))} | ${ms(of("window"))} | ${ms(of("session"))} | ${ms(of("instances"))} |`,
    );
  const read = (entry, field) =>
    field === "frame" || field === "main"
      ? entry[field]
      : (entry.shell?.[field] ?? null);
  starts.forEach((entry, index) =>
    row(`${index + 1}`, (field) => read(entry, field)),
  );
  if (starts.length > 1) {
    const later = starts.slice(1);
    row("median of 2 and later", (field) =>
      median(later.map((entry) => read(entry, field))),
    );
  }
  if (starts.some((entry) => entry.shell === null)) {
    console.log(
      "\nn/a in the last three columns: the build wrote no startup line to its log.",
    );
  }
  if (starts.some((entry) => entry.main === null)) {
    console.log(
      "\nn/a under Main screen: nobody is signed in, or the build does not mark it.",
    );
  }

  try {
    console.log(
      "\n| Memory | Shell working set | Shell private | WebView working set | WebView private | Processes |",
    );
    console.log("| --- | --- | --- | --- | --- | --- |");
    printMemory("after the start", memoryOf(open.child.pid));
    if (idleMinutes > 0) {
      console.error(`perf: leaving the launcher idle for ${idleMinutes} min`);
      await sleep(idleMinutes * 60_000);
      printMemory(`after ${idleMinutes} min idle`, memoryOf(open.child.pid));
    }

    if (options.page.length > 0) {
      console.log(
        "\n| Page | Step | Settled | Main thread blocked | Elements |",
      );
      console.log("| --- | --- | --- | --- | --- |");
      for (const label of options.page) {
        const steps = [["open", label, null]];
        if (options.filter) {
          steps.push([`filter "${options.filter}"`, null, options.filter]);
        }
        for (const [step, section, text] of steps) {
          const result = await open.page.call(
            changeAndSettle,
            SECTIONS,
            section,
            text,
          );
          if (result.missing) {
            console.log(`| ${label} | ${step} | ${result.missing} | | |`);
            break;
          }
          console.log(
            `| ${label} | ${step} | ${ms(result.settled)} | ${ms(result.blocked)} | ${result.elements} |`,
          );
        }
      }
    }
  } finally {
    await stop(open);
  }
}

main().catch((error) => fail(error.message));

import { beforeEach, describe, expect, test, vi } from "vitest";

const sent = vi.hoisted(() => [] as unknown[]);

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: (command: string, args: unknown) => {
    sent.push({ command, args });
    return Promise.resolve();
  },
}));

const {
  ReportGate,
  commandFailureText,
  describeError,
  loadChunk,
  logCommandFailure,
  logError,
  logFromUi,
  logUncaught,
} = await import("./ui-log");

const NOW = 1_700_000_000_000;

interface Sent {
  args: { report: { source: string; message: string } };
}

function messages(): string[] {
  return (sent as Sent[]).map(
    ({ args: { report } }) => `${report.source} ${report.message}`,
  );
}

beforeEach(() => {
  sent.length = 0;
});

describe("ReportGate", () => {
  test("lets a repeat through only after a quiet minute", () => {
    const gate = new ReportGate();
    expect(gate.admits("a", NOW)).toBe(true);
    expect(gate.admits("a", NOW + 59_000)).toBe(false);
    expect(gate.admits("a", NOW + 60_000)).toBe(true);
  });

  test("stops a loop of different reports at twenty a minute", () => {
    const gate = new ReportGate();
    const admitted = Array.from({ length: 30 }, (_, at) =>
      gate.admits(`report ${at}`, NOW + at),
    ).filter(Boolean);
    expect(admitted).toHaveLength(20);
    expect(gate.admits("later", NOW + 60_000)).toBe(true);
  });
});

describe("describeError", () => {
  test("an error is its stack, headed by its name and message", () => {
    const error = new TypeError("x is undefined");
    error.stack = "TypeError: x is undefined\n    at a (main.js:1:2)";
    expect(describeError(error)).toBe(error.stack);
    error.stack = "a@main.js:1:2";
    expect(describeError(error)).toBe(
      "TypeError: x is undefined\na@main.js:1:2",
    );
  });

  test("a failure is its kind and message, anything else as it reads", () => {
    expect(describeError({ kind: "network", message: "Offline." })).toBe(
      "network: Offline.",
    );
    expect(describeError("plain")).toBe("plain");
    expect(describeError({ a: 1 })).toBe('{"a":1}');
    expect(describeError(undefined)).toBe("undefined");
  });
});

describe("commandFailureText", () => {
  test("names the command and the failure's kind", () => {
    expect(
      commandFailureText("auth_restore", { kind: "network", message: "x" }),
    ).toBe("auth_restore failed: network");
    expect(commandFailureText("nope", "command nope not found")).toBe(
      "nope failed: command nope not found",
    );
  });
});

describe("reporting", () => {
  test("a report carries its level and source, and the same one is not sent twice in a row", () => {
    logFromUi("error", "render", "The page was not drawn.");
    logFromUi("error", "render", "The page was not drawn.");
    expect(sent).toEqual([
      {
        command: "log_frontend",
        args: {
          report: {
            level: "error",
            source: "render",
            message: "The page was not drawn.",
          },
        },
      },
    ]);
  });

  test("a long message is cut off at eight thousand characters", () => {
    logFromUi("warn", "render", "a".repeat(8_001));
    expect(messages()).toEqual([`render ${"a".repeat(8_000)}`]);
  });

  test("a failed command is logged once, not again when nobody handles it", () => {
    const failure = { kind: "pack-gone", message: "Gone." };
    logCommandFailure("pack_details", failure);
    logError("warn", "promise", failure);
    expect(messages()).toEqual(["command pack_details failed: pack-gone"]);
  });

  test("a chunk that fails to load is logged as a chunk, once", async () => {
    const failure = new TypeError(
      "Failed to fetch dynamically imported module: tauri://localhost/assets/b.js",
    );
    failure.stack = `TypeError: ${failure.message}`;
    await expect(loadChunk(() => Promise.reject(failure))).rejects.toBe(
      failure,
    );
    logError("error", "render", failure, "\nComponent stack:\n    at Settings");
    expect(messages()).toEqual([`chunk TypeError: ${failure.message}`]);
  });

  test("an uncaught error and an unhandled rejection reach the log", () => {
    const target = new EventTarget() as unknown as Window;
    const stop = logUncaught(target);
    const thrown = new Error("boom");
    thrown.stack = "Error: boom\n    at x (main.js:3:4)";
    target.dispatchEvent(
      Object.assign(new Event("error"), { error: thrown, message: "boom" }),
    );
    target.dispatchEvent(
      Object.assign(new Event("unhandledrejection"), { reason: "nobody" }),
    );
    stop();
    target.dispatchEvent(
      Object.assign(new Event("unhandledrejection"), { reason: "after" }),
    );
    expect(messages()).toEqual([
      "script Error: boom\n    at x (main.js:3:4)",
      "promise nobody",
    ]);
  });
});

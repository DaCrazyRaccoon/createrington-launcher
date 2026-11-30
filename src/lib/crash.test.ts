import { describe, expect, test } from "vitest";
import { crashText, isFlagRefusal } from "./crash";

describe("crashText", () => {
  test("names the exit code of a game that ended on its own", () => {
    expect(crashText({ code: 1, cause: null })).toBe(
      "Minecraft exited with code 1.",
    );
    expect(crashText({ code: -1073740791, cause: null })).toBe(
      "Minecraft exited with code -1073740791.",
    );
  });

  test("says the game was stopped from outside when there is no exit code", () => {
    expect(crashText({ code: null, cause: null })).toBe(
      "Minecraft was stopped from outside.",
    );
  });

  test("points a game that ran out of memory at Options", () => {
    expect(crashText({ code: 1, cause: { kind: "out-of-memory" } })).toBe(
      "Minecraft ran out of memory (exit code 1). Allocate more in Options.",
    );
    expect(crashText({ code: null, cause: { kind: "out-of-memory" } })).toBe(
      "Minecraft ran out of memory. Allocate more in Options.",
    );
  });

  test("names the argument Java refused", () => {
    expect(
      crashText({ code: 1, cause: { kind: "bad-flag", flag: "-XX:+Nope" } }),
    ).toBe(
      "Java rejected the argument -XX:+Nope (exit code 1). Disable arguments to start without them, or fix it in Options.",
    );
  });

  test("speaks of the arguments as a whole when Java did not name one", () => {
    expect(
      crashText({ code: null, cause: { kind: "bad-flag", flag: null } }),
    ).toBe(
      "Java rejected the arguments it was started with. Disable arguments to start without them, or fix them in Options.",
    );
  });
});

describe("isFlagRefusal", () => {
  test("is true only for a crash over the Java arguments", () => {
    expect(isFlagRefusal({ kind: "bad-flag", flag: null })).toBe(true);
    expect(isFlagRefusal({ kind: "out-of-memory" })).toBe(false);
    expect(isFlagRefusal(null)).toBe(false);
  });
});

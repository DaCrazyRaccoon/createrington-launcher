import { describe, expect, test } from "vitest";
import { crashText, isFlagRefusal } from "./crash";

describe("crashText", () => {
  test("names the exit code of a game that ended on its own", () => {
    expect(crashText({ code: 1, cause: null })).toBe(
      "Minecraft ended with exit code 1.",
    );
    expect(crashText({ code: -1073740791, cause: null })).toBe(
      "Minecraft ended with exit code -1073740791.",
    );
  });

  test("says the game was ended from outside when there is no exit code", () => {
    expect(crashText({ code: null, cause: null })).toBe(
      "Minecraft was ended from outside.",
    );
  });

  test("points a game that ran out of memory at Options", () => {
    expect(crashText({ code: 1, cause: { kind: "out-of-memory" } })).toBe(
      "Minecraft ran out of memory (exit code 1). You can give it more in Options.",
    );
    expect(crashText({ code: null, cause: { kind: "out-of-memory" } })).toBe(
      "Minecraft ran out of memory. You can give it more in Options.",
    );
  });

  test("names the argument Java refused", () => {
    expect(
      crashText({ code: 1, cause: { kind: "bad-flag", flag: "-XX:+Nope" } }),
    ).toBe(
      "Java refused the argument -XX:+Nope (exit code 1). Turn the arguments off to start without them, or fix it in Options.",
    );
  });

  test("speaks of the arguments as a whole when Java did not name one", () => {
    expect(
      crashText({ code: null, cause: { kind: "bad-flag", flag: null } }),
    ).toBe(
      "Java refused the arguments it was started with. Turn them off to start without them, or fix them in Options.",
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

import { describe, expect, test } from "vitest";
import {
  failureText,
  hasKind,
  isFailure,
  retryAtOf,
  retryLabel,
} from "./failure";

const NOW = 1_700_000_000_000;

describe("failureText", () => {
  test("a failure from Rust is told in its own words", () => {
    const refused = { kind: "disk-full", message: "The disk is full." };
    expect(failureText(refused, "Not saved.")).toBe("The disk is full.");
  });

  test("anything else is told in the caller's words", () => {
    expect(failureText(new Error("boom"), "Not saved.")).toBe("Not saved.");
    expect(failureText("boom", "Not saved.")).toBe("Not saved.");
    expect(failureText({ kind: "disk" }, "Not saved.")).toBe("Not saved.");
    expect(failureText(null, "Not saved.")).toBe("Not saved.");
    expect(failureText(undefined, "Not saved.")).toBe("Not saved.");
  });
});

describe("hasKind", () => {
  test("a failure of the kind asked for has it", () => {
    expect(hasKind({ kind: "cancelled", message: "x" }, "cancelled")).toBe(
      true,
    );
  });

  test("a failure of another kind and anything else does not", () => {
    expect(hasKind({ kind: "network", message: "x" }, "cancelled")).toBe(false);
    expect(hasKind({ kind: "cancelled" }, "cancelled")).toBe(false);
    expect(hasKind(new Error("cancelled"), "cancelled")).toBe(false);
    expect(hasKind("cancelled", "cancelled")).toBe(false);
    expect(hasKind(null, "cancelled")).toBe(false);
  });
});

describe("retryAtOf", () => {
  test("a failure that names a wait is retried once it has passed", () => {
    const limited = { kind: "rate-limited", message: "x", retryAfter: 7 };
    expect(retryAtOf(limited, NOW)).toBe(NOW + 7000);
  });

  test("a failure without a wait and anything else is retried at once", () => {
    expect(retryAtOf({ kind: "app", message: "x" }, NOW)).toBeNull();
    expect(retryAtOf(new Error("x"), NOW)).toBeNull();
    expect(retryAtOf(null, NOW)).toBeNull();
  });
});

describe("retryLabel", () => {
  test("counts the seconds down and rounds a started one up", () => {
    expect(retryLabel(NOW + 7000, NOW)).toBe("Try again in 7 s");
    expect(retryLabel(NOW + 6500, NOW)).toBe("Try again in 7 s");
    expect(retryLabel(NOW + 1, NOW)).toBe("Try again in 1 s");
  });

  test("a wait of a minute or more is told in minutes", () => {
    expect(retryLabel(NOW + 60_000, NOW)).toBe("Try again in 1 min");
    expect(retryLabel(NOW + 61_000, NOW)).toBe("Try again in 2 min");
    expect(retryLabel(NOW + 900_000, NOW)).toBe("Try again in 15 min");
  });

  test("no wait, or one that has passed, is a plain try again", () => {
    expect(retryLabel(null, NOW)).toBe("Try again");
    expect(retryLabel(NOW, NOW)).toBe("Try again");
    expect(retryLabel(NOW - 1, NOW)).toBe("Try again");
  });
});

describe("isFailure", () => {
  test("is true for what a command rejects with: a kind and a message", () => {
    expect(isFailure({ kind: "network", message: "Offline." })).toBe(true);
    expect(isFailure({ kind: "network", message: "", retryAfter: 7 })).toBe(
      true,
    );
  });

  test("is false for anything that lacks one of the two", () => {
    expect(isFailure({ kind: "network" })).toBe(false);
    expect(isFailure({ message: "Offline." })).toBe(false);
    expect(isFailure("network")).toBe(false);
    expect(isFailure(null)).toBe(false);
    expect(isFailure(undefined)).toBe(false);
  });

  test("is true for an error only once it carries a kind", () => {
    expect(isFailure(new Error("Offline."))).toBe(false);
    expect(isFailure(Object.assign(new Error("x"), { kind: "io" }))).toBe(true);
  });
});

import { describe, expect, test } from "vitest";
import { retryAtOf, retryLabel } from "./failure";

const NOW = 1_700_000_000_000;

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

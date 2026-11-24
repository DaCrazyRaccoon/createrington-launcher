import { describe, expect, test } from "vitest";
import { formatCount, formatDate } from "./format";

describe("formatDate", () => {
  test("prints the day of a moment the way the system writes a date", () => {
    const moment = "2026-10-31T12:00:00Z";

    expect(formatDate(moment)).toBe(new Date(moment).toLocaleDateString());
  });

  test("is nothing without a date or with one that cannot be read", () => {
    expect(formatDate(null)).toBeNull();
    expect(formatDate("")).toBeNull();
    expect(formatDate("yesterday")).toBeNull();
  });
});

describe("formatCount", () => {
  test("prints a small count as it is", () => {
    expect(formatCount(0)).toBe("0");
    expect(formatCount(999)).toBe("999");
  });

  test("shortens thousands, millions and billions to one decimal", () => {
    expect(formatCount(1_000)).toBe("1K");
    expect(formatCount(1_234)).toBe("1.2K");
    expect(formatCount(15_500_000)).toBe("15.5M");
    expect(formatCount(2_040_000_000)).toBe("2B");
  });
});

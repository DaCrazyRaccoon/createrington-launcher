import { describe, expect, test, vi } from "vitest";
import { releaseDay } from "./notes";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

describe("releaseDay", () => {
  test("writes a release's date out with the month by name", () => {
    const written = new Date(2026, 9, 31, 12).toLocaleDateString(undefined, {
      year: "numeric",
      month: "long",
      day: "numeric",
    });

    expect(releaseDay("2026-10-31")).toBe(written);
    expect(releaseDay("2026-10-31")).toContain("2026");
    expect(releaseDay("2026-10-31")).toContain("31");
  });

  test("keeps the day of a date at the edge of a year", () => {
    expect(releaseDay("2027-01-01")).toContain("2027");
    expect(releaseDay("2026-12-31")).toContain("2026");
  });

  test("is nothing for a date that cannot be read", () => {
    expect(releaseDay("soon")).toBeNull();
    expect(releaseDay("")).toBeNull();
  });
});

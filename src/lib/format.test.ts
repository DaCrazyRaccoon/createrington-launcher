import { describe, expect, test } from "vitest";
import { sizeLabel } from "./format";

describe("sizeLabel", () => {
  test("reads like a file manager", () => {
    expect(sizeLabel(1_400_000_000)).toBe("1.4 GB");
    expect(sizeLabel(12_400_000_000)).toBe("12 GB");
    expect(sizeLabel(212_300_000)).toBe("212 MB");
    expect(sizeLabel(4_000)).toBe("4 KB");
  });

  test("keeps one decimal below ten of a unit and none from ten on", () => {
    expect(sizeLabel(2_440_000)).toBe("2.4 MB");
    expect(sizeLabel(1_000_000)).toBe("1.0 MB");
    expect(sizeLabel(9_940_000)).toBe("9.9 MB");
    expect(sizeLabel(9_960_000)).toBe("10 MB");
    expect(sizeLabel(12_300_000)).toBe("12 MB");
    expect(sizeLabel(9_960_000_000)).toBe("10 GB");
  });

  test("never shows a thousand of the smaller unit", () => {
    expect(sizeLabel(999_400)).toBe("999 KB");
    expect(sizeLabel(999_600)).toBe("1.0 MB");
    expect(sizeLabel(999_400_000)).toBe("999 MB");
    expect(sizeLabel(999_600_000)).toBe("1.0 GB");
  });

  test("never shows nothing for a file that is there", () => {
    expect(sizeLabel(0)).toBe("1 KB");
    expect(sizeLabel(300)).toBe("1 KB");
  });
});

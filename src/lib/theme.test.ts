import { describe, expect, test } from "vitest";
import { lookOf } from "./theme";

describe("lookOf", () => {
  test("names the look of each choice", () => {
    expect(lookOf("dark", false)).toBe("dark");
    expect(lookOf("oled", false)).toBe("oled");
    expect(lookOf("light", true)).toBe("light");
  });

  test("never follows the system into OLED", () => {
    expect(lookOf("system", true)).toBe("dark");
    expect(lookOf("system", false)).toBe("light");
  });
});

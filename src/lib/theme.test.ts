import { describe, expect, test } from "vitest";
import { isDark, lookOf } from "./theme";

describe("isDark", () => {
  test("keeps the player's choice whatever the system is set to", () => {
    expect(isDark("dark", false)).toBe(true);
    expect(isDark("oled", false)).toBe(true);
    expect(isDark("light", true)).toBe(false);
  });

  test("follows the system when the player chose System", () => {
    expect(isDark("system", true)).toBe(true);
    expect(isDark("system", false)).toBe(false);
  });
});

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

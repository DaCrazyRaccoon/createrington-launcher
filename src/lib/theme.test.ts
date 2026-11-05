import { describe, expect, test } from "vitest";
import { isDark } from "./theme";

describe("isDark", () => {
  test("keeps the player's choice whatever the system is set to", () => {
    expect(isDark("dark", false)).toBe(true);
    expect(isDark("light", true)).toBe(false);
  });

  test("follows the system when the player chose System", () => {
    expect(isDark("system", true)).toBe(true);
    expect(isDark("system", false)).toBe(false);
  });
});

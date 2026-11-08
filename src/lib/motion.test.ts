import { describe, expect, test } from "vitest";
import { reducesMotion } from "./motion";

describe("reducesMotion", () => {
  test("follows the system until the player chooses", () => {
    expect(reducesMotion("system", true)).toBe(true);
    expect(reducesMotion("system", false)).toBe(false);
  });

  test("keeps the player's choice whatever the system asks", () => {
    expect(reducesMotion("on", false)).toBe(true);
    expect(reducesMotion("off", true)).toBe(false);
  });
});

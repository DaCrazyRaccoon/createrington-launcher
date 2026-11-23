import { describe, expect, test } from "vitest";
import { gameFieldOf, SIZE_REFUSED } from "./gameForm";
import { SIZE_NOT_WHOLE } from "./gameWindow";

describe("gameFieldOf", () => {
  test.each([
    ["flag", "extraFlags"],
    ["environment", "environment"],
    ["java", "java"],
    ["pre-launch", "preLaunch"],
    ["wrapper", "wrapper"],
    ["post-exit", "postExit"],
    ["window-size", "windowWidth"],
  ])("a %s failure belongs to the %s field", (kind, field) => {
    expect(gameFieldOf({ kind, message: "Refused." })).toBe(field);
  });

  test("a failure of the whole save belongs to no field", () => {
    expect(gameFieldOf({ kind: "settings", message: "Read-only." })).toBeNull();
    expect(gameFieldOf(new Error("no kind"))).toBeNull();
    expect(gameFieldOf(null)).toBeNull();
  });
});

describe("SIZE_REFUSED", () => {
  test("names the width, where the size row shows it", () => {
    expect(SIZE_REFUSED).toEqual({
      field: "windowWidth",
      message: SIZE_NOT_WHOLE,
    });
  });
});

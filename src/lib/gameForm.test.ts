import { describe, expect, test } from "vitest";
import {
  gameFieldOf,
  isJvmDefault,
  NO_JVM_EXTRAS,
  SIZE_REFUSED,
  sizePatchOf,
  switchOf,
} from "./gameForm";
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

describe("switchOf", () => {
  test("names the switch of a typed line", () => {
    expect(switchOf("extraFlags")).toBe("extraFlagsOn");
    expect(switchOf("postExit")).toBe("postExitOn");
  });
});

describe("isJvmDefault", () => {
  test("is the launcher's Java with no arguments and no variables", () => {
    expect(isJvmDefault(false, NO_JVM_EXTRAS)).toBe(true);
  });

  test("is not while a Java of its own is chosen", () => {
    expect(isJvmDefault(true, NO_JVM_EXTRAS)).toBe(false);
  });

  test.each([
    { extraFlags: "-Xss2m" },
    { extraFlagsOn: true },
    { environment: "A=1" },
    { environmentOn: true },
  ])("is not with %o", (extra) => {
    expect(isJvmDefault(false, { ...NO_JVM_EXTRAS, ...extra })).toBe(false);
  });
});

describe("sizePatchOf", () => {
  const typed = { windowWidth: "1280", windowHeight: "720" };

  test("changes the typed side and carries the other along", () => {
    expect(sizePatchOf(typed, "width", "1600")).toEqual({
      windowWidth: "1600",
      windowHeight: "720",
    });
    expect(sizePatchOf(typed, "height", "")).toEqual({
      windowWidth: "1280",
      windowHeight: "",
    });
  });

  test("starts from two empty fields before the values are read", () => {
    expect(sizePatchOf(null, "height", "9")).toEqual({
      windowWidth: "",
      windowHeight: "9",
    });
  });
});

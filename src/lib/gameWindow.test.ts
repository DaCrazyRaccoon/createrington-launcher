import { describe, expect, it } from "vitest";
import {
  GAMES_OWN_SIZE,
  isGamesOwnSize,
  launcherWindowKey,
  parseSize,
  sizeFields,
  sizeHintOf,
  sizeText,
} from "./gameWindow";

describe("parseSize", () => {
  it("takes two whole numbers and nothing else", () => {
    expect(parseSize("1280", " 720 ")).toEqual({ width: 1280, height: 720 });
    expect(parseSize("", "720")).toBeNull();
    expect(parseSize("1280", "")).toBeNull();
    expect(parseSize("12.5", "720")).toBeNull();
    expect(parseSize("-1280", "720")).toBeNull();
    expect(parseSize("1e3", "720")).toBeNull();
    expect(parseSize("1280px", "720")).toBeNull();
    expect(parseSize("1234567", "720")).toBeNull();
  });
});

describe("sizeText and sizeFields", () => {
  it("show a size with a multiplication sign and fill the fields from it", () => {
    expect(sizeText({ width: 1280, height: 720 })).toBe("1280 × 720");
    expect(sizeFields({ width: 1280, height: 720 })).toEqual({
      width: "1280",
      height: "720",
    });
    expect(sizeFields(null)).toEqual({ width: "", height: "" });
  });
});

describe("launcherWindowKey", () => {
  it("changes only with what reaches the game", () => {
    const off = launcherWindowKey({
      windowSize: { width: 1280, height: 720 },
      windowSizeOn: false,
      fullscreen: false,
    });
    expect(off).toBe(
      launcherWindowKey({
        windowSize: null,
        windowSizeOn: true,
        fullscreen: false,
      }),
    );
    expect(off).not.toBe(
      launcherWindowKey({
        windowSize: { width: 1280, height: 720 },
        windowSizeOn: true,
        fullscreen: false,
      }),
    );
    expect(off).not.toBe(
      launcherWindowKey({
        windowSize: null,
        windowSizeOn: false,
        fullscreen: true,
      }),
    );
  });
});

describe("sizeHintOf", () => {
  it("says when the size applies: at the start, or after leaving fullscreen", () => {
    expect(sizeHintOf(false)).toBe("Width and height the game opens with");
    expect(sizeHintOf(true)).toBe("Width and height after leaving fullscreen");
  });
});

describe("isGamesOwnSize", () => {
  it("is true only for the size Minecraft opens with by itself", () => {
    expect(isGamesOwnSize({ width: 854, height: 480 })).toBe(true);
    expect(isGamesOwnSize({ ...GAMES_OWN_SIZE })).toBe(true);
    expect(isGamesOwnSize({ width: 854, height: 481 })).toBe(false);
    expect(isGamesOwnSize({ width: 855, height: 480 })).toBe(false);
    expect(isGamesOwnSize({ width: 480, height: 854 })).toBe(false);
  });
});

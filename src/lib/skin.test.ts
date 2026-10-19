import { describe, expect, test } from "vitest";
import { isLegacySkin, legacyHatIsDrawn } from "./skin";

const WIDTH = 64;
const HEIGHT = 32;

function opaqueSkin(): Uint8ClampedArray {
  return new Uint8ClampedArray(WIDTH * HEIGHT * 4).fill(255);
}

function clear(pixels: Uint8ClampedArray, x: number, y: number, alpha = 0) {
  pixels[(y * WIDTH + x) * 4 + 3] = alpha;
}

describe("isLegacySkin", () => {
  test("a skin half as tall as wide is legacy", () => {
    expect(isLegacySkin(64, 32)).toBe(true);
    expect(isLegacySkin(128, 64)).toBe(true);
  });

  test("a square skin is not", () => {
    expect(isLegacySkin(64, 64)).toBe(false);
    expect(isLegacySkin(128, 128)).toBe(false);
  });
});

describe("legacyHatIsDrawn", () => {
  test("a hat area without a see-through pixel is not drawn", () => {
    expect(legacyHatIsDrawn(opaqueSkin(), WIDTH, HEIGHT)).toBe(false);
  });

  test("one see-through pixel in the hat area draws it", () => {
    const pixels = opaqueSkin();
    clear(pixels, 40, 8);
    expect(legacyHatIsDrawn(pixels, WIDTH, HEIGHT)).toBe(true);
  });

  test("a pixel that is barely see-through counts", () => {
    const pixels = opaqueSkin();
    clear(pixels, 63, 31, 127);
    expect(legacyHatIsDrawn(pixels, WIDTH, HEIGHT)).toBe(true);
    clear(pixels, 63, 31, 128);
    expect(legacyHatIsDrawn(pixels, WIDTH, HEIGHT)).toBe(false);
  });

  test("a see-through pixel on the left half does not count", () => {
    const pixels = opaqueSkin();
    clear(pixels, 8, 8);
    clear(pixels, 31, 31);
    expect(legacyHatIsDrawn(pixels, WIDTH, HEIGHT)).toBe(false);
  });
});

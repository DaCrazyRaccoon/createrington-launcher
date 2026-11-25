import { describe, expect, it } from "vitest";
import { isSheetSize, wholeSheetOf } from "./sheet";

const WIDTH = 64;

function legacy(hatAlpha: number): Uint8ClampedArray {
  const pixels = new Uint8ClampedArray(WIDTH * 32 * 4);
  for (let y = 0; y < 32; y++) {
    for (let x = 0; x < WIDTH; x++) {
      const at = (y * WIDTH + x) * 4;
      pixels[at] = x;
      pixels[at + 1] = y;
      pixels[at + 3] = x >= 32 && y < 16 ? hatAlpha : 255;
    }
  }
  return pixels;
}

function at(pixels: Uint8ClampedArray, x: number, y: number): number[] {
  const start = (y * WIDTH + x) * 4;
  return Array.from(pixels.subarray(start, start + 4));
}

describe("the size of a skin", () => {
  it("is 64 wide and 64 or 32 tall", () => {
    expect(isSheetSize(64, 64)).toBe(true);
    expect(isSheetSize(64, 32)).toBe(true);
    expect(isSheetSize(128, 128)).toBe(false);
    expect(isSheetSize(32, 64)).toBe(false);
  });
});

describe("a skin in the old layout", () => {
  it("is returned as it is when it has the whole layout already", () => {
    const whole = new Uint8ClampedArray(WIDTH * WIDTH * 4);
    expect(wholeSheetOf(whole, 64)).toBe(whole);
  });

  it("keeps its upper half and gets a left leg and arm mirrored from the right ones", () => {
    const whole = wholeSheetOf(legacy(0), 32);

    expect(whole.length).toBe(WIDTH * WIDTH * 4);
    expect(at(whole, 10, 10)).toEqual([10, 10, 0, 255]);
    expect(at(whole, 20, 52)).toEqual([7, 20, 0, 255]);
    expect(at(whole, 23, 63)).toEqual([4, 31, 0, 255]);
    expect(at(whole, 24, 52)).toEqual([3, 20, 0, 255]);
    expect(at(whole, 16, 52)).toEqual([11, 20, 0, 255]);
    expect(at(whole, 36, 52)).toEqual([47, 20, 0, 255]);
    expect(at(whole, 40, 52)).toEqual([43, 20, 0, 255]);
    expect(at(whole, 0, 40)).toEqual([0, 0, 0, 0]);
  });

  it("loses a hat that was painted as a solid block", () => {
    expect(at(wholeSheetOf(legacy(255), 32), 40, 8)).toEqual([0, 0, 0, 0]);
    expect(at(wholeSheetOf(legacy(0), 32), 8, 8)).toEqual([8, 8, 0, 255]);
  });
});

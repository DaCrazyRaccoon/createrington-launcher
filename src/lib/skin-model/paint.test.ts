import { describe, expect, it } from "vitest";
import {
  blankSheet,
  colourAt,
  coloursOf,
  fillAt,
  hexOf,
  lineBetween,
  mirroredAt,
  paintAt,
  regionAt,
  regionLabel,
  regionsOf,
  rgbOf,
} from "./paint";

const RED = hexOf(255, 0, 0);
const BLUE = hexOf(0, 0, 255);

function empty(): Uint8ClampedArray {
  return new Uint8ClampedArray(64 * 64 * 4);
}

describe("the regions of a skin", () => {
  it("are six faces for each of the six parts, on both layers", () => {
    expect(regionsOf("classic")).toHaveLength(6 * 6 * 2);
  });

  it("name the face a pixel belongs to, and none between the faces", () => {
    const regions = regionsOf("classic");
    const face = regionAt(regions, 8, 8);
    const hat = regionAt(regions, 40, 8);

    expect(face && regionLabel(face)).toBe("Head, front");
    expect(hat && regionLabel(hat)).toBe("Head, front, outer layer");
    expect(regionAt(regions, 0, 0)).toBeNull();
    expect(regionAt(regions, 63, 0)).toBeNull();
  });

  it("give a slim arm three columns on its front", () => {
    const slim = regionAt(regionsOf("slim"), 44, 20);
    expect(slim?.area).toEqual([44, 20, 3, 12]);
    expect(regionAt(regionsOf("slim"), 54, 20)).toBeNull();
    expect(regionAt(regionsOf("classic"), 54, 20)?.face).toBe("back");
  });
});

describe("the mirrored pixel", () => {
  const regions = regionsOf("classic");

  it("is across the middle on the head and the body", () => {
    expect(mirroredAt(regions, 8, 8)).toEqual([15, 8]);
    expect(mirroredAt(regions, 20, 20)).toEqual([27, 20]);
    expect(mirroredAt(regions, 0, 8)).toEqual([23, 8]);
  });

  it("is on the other arm or leg, the outer side staying outside", () => {
    expect(mirroredAt(regions, 44, 20)).toEqual([39, 52]);
    expect(mirroredAt(regions, 40, 20)).toEqual([43, 52]);
    expect(mirroredAt(regions, 4, 20)).toEqual([23, 52]);
    expect(mirroredAt(regions, 39, 52)).toEqual([44, 20]);
    expect(mirroredAt(regions, 44, 36)).toEqual([55, 52]);
  });

  it("is nowhere for a pixel no face uses", () => {
    expect(mirroredAt(regions, 0, 0)).toBeNull();
  });
});

describe("painting", () => {
  const regions = regionsOf("classic");

  it("colours a pixel, and its twin when mirrored", () => {
    const pixels = empty();

    expect(paintAt(pixels, regions, [8, 8], RED, false)).toBe(true);
    expect(paintAt(pixels, regions, [8, 8], RED, false)).toBe(false);
    expect(colourAt(pixels, 8, 8)).toBe(RED);
    expect(colourAt(pixels, 15, 8)).toBeNull();

    paintAt(pixels, regions, [9, 9], BLUE, true);
    expect(colourAt(pixels, 9, 9)).toBe(BLUE);
    expect(colourAt(pixels, 14, 9)).toBe(BLUE);
  });

  it("leaves pixels no face uses alone", () => {
    const pixels = empty();
    expect(paintAt(pixels, regions, [0, 0], RED, false)).toBe(false);
    expect(colourAt(pixels, 0, 0)).toBeNull();
  });

  it("erases on the outer layer only", () => {
    const pixels = empty();
    paintAt(pixels, regions, [8, 8], RED, false);
    paintAt(pixels, regions, [40, 8], RED, false);

    expect(paintAt(pixels, regions, [8, 8], null, false)).toBe(false);
    expect(paintAt(pixels, regions, [40, 8], null, false)).toBe(true);
    expect(colourAt(pixels, 8, 8)).toBe(RED);
    expect(colourAt(pixels, 40, 8)).toBeNull();
  });
});

describe("filling", () => {
  const regions = regionsOf("classic");

  it("colours the touching pixels of one colour and stops at the face", () => {
    const pixels = empty();
    paintAt(pixels, regions, [10, 8], BLUE, false);

    expect(fillAt(pixels, regions, [8, 8], RED, false)).toBe(true);

    expect(colourAt(pixels, 8, 8)).toBe(RED);
    expect(colourAt(pixels, 15, 15)).toBe(RED);
    expect(colourAt(pixels, 10, 8)).toBe(BLUE);
    expect(colourAt(pixels, 16, 8)).toBeNull();
    expect(colourAt(pixels, 8, 7)).toBeNull();
    expect(fillAt(pixels, regions, [8, 8], RED, false)).toBe(false);
  });

  it("fills the twin face too when mirrored", () => {
    const pixels = empty();
    fillAt(pixels, regions, [44, 20], RED, true);

    expect(colourAt(pixels, 47, 31)).toBe(RED);
    expect(colourAt(pixels, 36, 52)).toBe(RED);
    expect(colourAt(pixels, 39, 63)).toBe(RED);
  });
});

describe("lineBetween", () => {
  it("leaves no gap between two pixels of a fast stroke", () => {
    expect(lineBetween([0, 0], [3, 1])).toEqual([
      [0, 0],
      [1, 0],
      [2, 1],
      [3, 1],
    ]);
    expect(lineBetween([2, 2], [2, 2])).toEqual([[2, 2]]);
    expect(lineBetween([3, 0], [0, 0])).toHaveLength(4);
  });
});

describe("colours", () => {
  it("go to and from their hex form", () => {
    expect(hexOf(58, 123, 213)).toMatch(/^#3a7bd5$/);
    expect(rgbOf(hexOf(58, 123, 213))).toEqual([58, 123, 213]);
  });

  it("of a skin are listed by how much of it they cover", () => {
    const pixels = empty();
    const regions = regionsOf("classic");
    fillAt(pixels, regions, [8, 8], RED, false);
    paintAt(pixels, regions, [20, 20], BLUE, false);

    expect(coloursOf(pixels, 8)).toEqual([RED, BLUE]);
    expect(coloursOf(pixels, 1)).toEqual([RED]);
  });
});

describe("a new skin", () => {
  it("starts with every body face painted and an empty outer layer", () => {
    const pixels = blankSheet("classic");

    expect(colourAt(pixels, 8, 8)).toBe(hexOf(200, 200, 200));
    expect(colourAt(pixels, 20, 20)).toBe(hexOf(169, 169, 169));
    expect(colourAt(pixels, 40, 8)).toBeNull();
    expect(colourAt(pixels, 0, 0)).toBeNull();
  });
});

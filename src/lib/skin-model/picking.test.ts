import { describe, expect, it } from "vitest";
import { partsOf, SHEET_SIDE, type Vector } from "./parts";
import { pixelUnder } from "./picking";
import { type Ray, type Stance } from "./pose";

const PARTS = partsOf("classic");
const EVERY = new Set([0, 1, 2, 3, 4, 5]);
const STANDING: Stance = { shown: EVERY, layer: "both", apart: 0, aims: [] };
const EMPTY = new Uint8ClampedArray(SHEET_SIDE * SHEET_SIDE * 4);

function rayFrom(from: Vector, along: Vector): Ray {
  return { from, along };
}

const AT_THE_FACE = rayFrom([0.5, 28.5, 60], [0, 0, -1]);

describe("pixelUnder", () => {
  it("names the pixel of the base layer where the outer one is empty", () => {
    expect(pixelUnder(PARTS, STANDING, AT_THE_FACE, EMPTY)).toEqual({
      x: 12,
      y: 11,
      part: 0,
      outer: false,
    });
  });

  it("names the outer pixel when something is painted there", () => {
    const pixels = new Uint8ClampedArray(EMPTY);
    pixels[(11 * SHEET_SIDE + 44) * 4 + 3] = 255;
    expect(pixelUnder(PARTS, STANDING, AT_THE_FACE, pixels)).toEqual({
      x: 44,
      y: 11,
      part: 0,
      outer: true,
    });
  });

  it("names an empty outer pixel when only the outer layer is painted on", () => {
    const outer: Stance = { ...STANDING, layer: "outer" };
    expect(pixelUnder(PARTS, outer, AT_THE_FACE, EMPTY)?.outer).toBe(true);
  });

  it("never names an outer pixel when only the base layer is shown", () => {
    const pixels = new Uint8ClampedArray(EMPTY).fill(255);
    const base: Stance = { ...STANDING, layer: "base" };
    expect(pixelUnder(PARTS, base, AT_THE_FACE, pixels)?.outer).toBe(false);
  });

  it("names the back of the head from behind", () => {
    const behind = rayFrom([0.5, 28.5, -60], [0, 0, 1]);
    expect(pixelUnder(PARTS, STANDING, behind, EMPTY)).toMatchObject({
      x: 27,
      y: 11,
      part: 0,
    });
  });

  it("names the top and the sides", () => {
    const above = rayFrom([0.5, 80, 0.5], [0, -1, 0]);
    expect(pixelUnder(PARTS, STANDING, above, EMPTY)).toMatchObject({
      x: 12,
      y: 4,
      part: 0,
    });
    const beside = rayFrom([60, 28.5, 0.5], [-1, 0, 0]);
    expect(pixelUnder(PARTS, STANDING, beside, EMPTY)).toMatchObject({
      x: 19,
      y: 11,
      part: 0,
    });
  });

  it("looks through a part that is hidden", () => {
    const headless: Stance = { ...STANDING, shown: new Set([1, 2, 3, 4, 5]) };
    expect(pixelUnder(PARTS, headless, AT_THE_FACE, EMPTY)).toBeNull();
  });

  it("names the nearest part when two lie behind each other", () => {
    const through = rayFrom([60, 18, 0.5], [-1, 0, 0]);
    expect(pixelUnder(PARTS, STANDING, through, EMPTY)?.part).toBe(3);
  });

  it("follows a part that was moved away", () => {
    const apart: Stance = { ...STANDING, apart: 1 };
    expect(pixelUnder(PARTS, apart, AT_THE_FACE, EMPTY)).toBeNull();
    const higher = rayFrom([0.5, 33.5, 60], [0, 0, -1]);
    expect(pixelUnder(PARTS, apart, higher, EMPTY)).toMatchObject({
      x: 12,
      y: 11,
    });
  });

  it("follows an arm that was turned", () => {
    const raised: Stance = {
      ...STANDING,
      aims: [null, null, null, [1, 0, 0], null, null],
    };
    const atTheHand = rayFrom([6, 14, 60], [0, 0, -1]);
    expect(pixelUnder(PARTS, STANDING, atTheHand, EMPTY)?.part).toBe(3);
    expect(pixelUnder(PARTS, raised, atTheHand, EMPTY)).toBeNull();
    const outThere = rayFrom([14, 22, 60], [0, 0, -1]);
    expect(pixelUnder(PARTS, raised, outThere, EMPTY)?.part).toBe(3);
  });

  it("names nothing beside the player", () => {
    const beside = rayFrom([30, 28.5, 60], [0, 0, -1]);
    expect(pixelUnder(PARTS, STANDING, beside, EMPTY)).toBeNull();
  });
});

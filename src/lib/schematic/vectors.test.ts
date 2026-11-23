import { describe, expect, it } from "vitest";
import { mat4 } from "gl-matrix";
import { clamp01, smoothstep, transformed } from "./vectors";

describe("transformed", () => {
  it("turns a point, then moves it", () => {
    const quarterTurn = mat4.fromYRotation(mat4.create(), Math.PI / 2);
    const placement = mat4.fromTranslation(mat4.create(), [10, 20, 30]);
    mat4.multiply(placement, placement, quarterTurn);
    const [x, y, z] = transformed([1, 2, 0], placement);
    expect(x).toBeCloseTo(10, 6);
    expect(y).toBeCloseTo(22, 6);
    expect(z).toBeCloseTo(29, 6);
  });

  it("lands a quarter turn on the whole number, so a cell is never off by one", () => {
    const placement = mat4.fromRotationTranslation(
      mat4.create(),
      [0, Math.SQRT1_2, 0, Math.SQRT1_2],
      [10.5, 0, 3.5],
    );
    expect(transformed([0.5, 0.5, 3.5], placement)).toEqual([14, 0.5, 3]);
  });

  it("comes back through the inverse", () => {
    const placement = mat4.fromRotationTranslation(
      mat4.create(),
      [0, Math.SQRT1_2, 0, Math.SQRT1_2],
      [3, 2, 1],
    );
    const inverse = mat4.invert(mat4.create(), placement);
    const back = transformed(transformed([4, 5, 6], placement), inverse);
    expect(back[0]).toBeCloseTo(4, 5);
    expect(back[1]).toBeCloseTo(5, 5);
    expect(back[2]).toBeCloseTo(6, 5);
  });
});

describe("clamp01", () => {
  it("keeps a value between 0 and 1", () => {
    expect(clamp01(-0.5)).toBe(0);
    expect(clamp01(0.25)).toBe(0.25);
    expect(clamp01(7)).toBe(1);
  });
});

describe("smoothstep", () => {
  it("starts and ends flat and passes the middle at a half", () => {
    expect(smoothstep(0)).toBe(0);
    expect(smoothstep(1)).toBe(1);
    expect(smoothstep(0.5)).toBe(0.5);
    expect(smoothstep(0.1)).toBeLessThan(0.1);
    expect(smoothstep(0.9)).toBeGreaterThan(0.9);
  });
});

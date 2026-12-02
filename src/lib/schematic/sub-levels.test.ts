import { describe, expect, it } from "vitest";
import { mat4 } from "gl-matrix";
import type { SubLevel } from "../schematics";
import { castRay } from "./camera";
import { cellAround, cornersOf, placementOf, rayInto } from "./sub-levels";
import { transformed } from "./vectors";

const TURRET: SubLevel = {
  size: [2, 1, 1],
  blocks: [0, 0, 0, 0, 1, 0, 0, 0],
  position: [3, 2, 1],
  orientation: [0, Math.SQRT1_2, 0, Math.SQRT1_2],
};

function close(a: number[], b: number[]) {
  for (const [at, value] of a.entries()) {
    expect(value).toBeCloseTo(b[at], 6);
  }
}

describe("placementOf", () => {
  it("turns the box about its low corner, then moves that corner to its place", () => {
    const placement = placementOf(TURRET);
    close(transformed([0, 0, 0], placement), [3, 2, 1]);
    close(transformed([2, 0, 0], placement), [3, 2, -1]);
    close(transformed([0, 1, 0], placement), [3, 3, 1]);
    close(transformed([0, 0, 1], placement), [4, 2, 1]);
  });

  it("leaves an upright box where its corner is", () => {
    const upright = placementOf({ ...TURRET, orientation: [0, 0, 0, 1] });
    close(transformed([2, 1, 1], upright), [5, 3, 2]);
  });
});

describe("cornersOf", () => {
  it("answers the eight corners of the box as the file places them", () => {
    const corners = cornersOf(TURRET);
    expect(corners).toHaveLength(8);
    const low = [0, 1, 2].map((axis) =>
      Math.min(...corners.map((corner) => corner[axis])),
    );
    const high = [0, 1, 2].map((axis) =>
      Math.max(...corners.map((corner) => corner[axis])),
    );
    close(low, [3, 2, -1]);
    close(high, [4, 3, 1]);
  });
});

describe("cellAround", () => {
  it("names the block of the main structure a block's middle lies in, never below the floor", () => {
    const placement = placementOf(TURRET);
    expect(cellAround([0, 0, 0], placement)).toEqual([3, 2, 0]);
    expect(cellAround([1, 0, 0], placement)).toEqual([3, 2, -1]);
    const sunk = placementOf({ ...TURRET, position: [3, -4, 1] });
    expect(cellAround([0, 0, 0], sunk)).toEqual([3, 0, 0]);
  });
});

describe("rayInto", () => {
  it("carries a ray into the box, so a block is hit where it is drawn", () => {
    const inverse = mat4.invert(mat4.create(), placementOf(TURRET));
    if (!inverse) throw new Error("no way back");
    const ray = rayInto(
      { origin: [3.5, 2.5, -9], direction: [0, 0, 1] },
      inverse,
    );
    close(ray.origin, [10, 0.5, 0.5]);
    close(ray.direction, [-1, 0, 0]);
    const hit = castRay(ray, TURRET.size, 100, () => [
      { min: [0, 0, 0], max: [1, 1, 1] },
    ]);
    expect(hit?.cell).toEqual([1, 0, 0]);
    expect(hit?.distance).toBeCloseTo(8, 6);
  });
});

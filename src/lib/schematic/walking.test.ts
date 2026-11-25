import { describe, expect, it } from "vitest";
import {
  BODY_HEIGHT,
  bodyBox,
  moveBody,
  standingSpot,
  sweep,
  type Body,
} from "./walking";
import type { Box, Vec3 } from "./vectors";

function cube(x: number, y: number, z: number): Box {
  return { min: [x, y, z], max: [x + 1, y + 1, z + 1] };
}

const FLOOR: Box = { min: [-100, -1, -100], max: [100, 0, 100] };

function world(...blocks: Box[]) {
  return (min: Vec3, max: Vec3) =>
    [FLOOR, ...blocks].filter((box) =>
      [0, 1, 2].every(
        (axis) => box.max[axis] > min[axis] && box.min[axis] < max[axis],
      ),
    );
}

function standing(x: number, y: number, z: number): Body {
  return { feet: [x, y, z], velocity: [0, 0, 0], onGround: true };
}

describe("sweep", () => {
  it("stops at the face of a block in the way and ignores blocks beside", () => {
    const box = bodyBox([0.5, 0, 0.5]);
    expect(sweep(box, 0, 2, [cube(2, 0, 0)])).toBeCloseTo(1.2, 9);
    expect(sweep(box, 0, 2, [cube(2, 0, 5)])).toBe(2);
    expect(sweep(box, 0, -2, [cube(-2, 0, 0)])).toBeCloseTo(-1.2, 9);
    expect(sweep(box, 1, -1, [FLOOR])).toBe(0);
    expect(sweep(box, 1, 1, [cube(0, BODY_HEIGHT + 0.5, 0)])).toBeCloseTo(
      0.5,
      9,
    );
  });
});

describe("moveBody", () => {
  it("lands on the floor and reports the ground", () => {
    const body: Body = {
      feet: [0.5, 2, 0.5],
      velocity: [0, -5, 0],
      onGround: false,
    };
    const moved = moveBody(body, [0, -5, 0], world());
    expect(moved.feet[1]).toBe(0);
    expect(moved.onGround).toBe(true);
    expect(moved.velocity[1]).toBe(0);
  });

  it("walks up a slab and a full step, but not a wall", () => {
    const slab: Box = { min: [1, 0, 0], max: [2, 0.5, 1] };
    const onSlab = moveBody(standing(0.5, 0, 0.5), [1, -0.01, 0], world(slab));
    expect(onSlab.feet[0]).toBeCloseTo(1.5, 9);
    expect(onSlab.feet[1]).toBeCloseTo(0.5, 9);
    expect(onSlab.onGround).toBe(true);
    const wall = moveBody(
      standing(0.5, 0, 0.5),
      [1, -0.01, 0],
      world(cube(1, 0, 0)),
    );
    expect(wall.feet[0]).toBeCloseTo(0.7, 9);
    expect(wall.feet[1]).toBe(0);
    expect(wall.velocity[0]).toBe(0);
  });

  it("slides along a wall instead of sticking to it", () => {
    const moved = moveBody(
      standing(0.5, 0, 0.5),
      [1, -0.01, 1],
      world(cube(1, 0, 0), cube(1, 0, 1), cube(1, 0, 2)),
    );
    expect(moved.feet[0]).toBeCloseTo(0.7, 9);
    expect(moved.feet[2]).toBeCloseTo(1.5, 9);
  });

  it("is stopped by a ceiling when jumping", () => {
    const body: Body = {
      feet: [0.5, 0, 0.5],
      velocity: [0, 9, 0],
      onGround: true,
    };
    const moved = moveBody(body, [0, 0.5, 0], world(cube(0, 2, 0)));
    expect(moved.feet[1]).toBeCloseTo(2 - BODY_HEIGHT, 9);
    expect(moved.velocity[1]).toBe(0);
    expect(moved.onGround).toBe(false);
  });
});

describe("standingSpot", () => {
  it("lifts a body out of the blocks it starts in and never below the floor", () => {
    const spot = standingSpot(
      [0.5, 0.3, 0.5],
      world(cube(0, 0, 0), cube(0, 1, 0)),
      20,
    );
    expect(spot).toEqual([0.5, 2, 0.5]);
    expect(standingSpot([0.5, -4, 0.5], world(), 20)).toEqual([0.5, 0, 0.5]);
    expect(standingSpot([3.5, 7, 3.5], world(), 20)).toEqual([3.5, 7, 3.5]);
  });
});

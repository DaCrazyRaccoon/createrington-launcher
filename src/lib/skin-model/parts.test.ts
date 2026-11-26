import { describe, expect, it } from "vitest";
import {
  armWidthOf,
  FLOATS_PER_VERTEX,
  frontOf,
  meshOf,
  partsOf,
  VIEW,
} from "./parts";

const FACES = 6;
const VERTICES_PER_FACE = 6;
const PARTS = 6;

function vertexAt(vertices: Float32Array, index: number): number[] {
  const start = index * FLOATS_PER_VERTEX;
  return Array.from(vertices.subarray(start, start + FLOATS_PER_VERTEX));
}

describe("the parts of a player", () => {
  it("has arms three pixels wide when slim and four when classic", () => {
    expect(armWidthOf("slim")).toBe(3);
    expect(armWidthOf("classic")).toBe(4);
    const [, , rightArm, leftArm] = partsOf("slim");
    expect([rightArm.x, rightArm.w]).toEqual([-7, 3]);
    expect([leftArm.x, leftArm.w]).toEqual([4, 3]);
  });

  it("stands on the ground and is 32 pixels tall", () => {
    const parts = partsOf("classic");
    expect(Math.min(...parts.map((part) => part.y))).toBe(0);
    expect(Math.max(...parts.map((part) => part.y + part.h))).toBe(32);
  });
});

describe("the mesh of a player", () => {
  it("draws the body first and the outer layer after it", () => {
    const mesh = meshOf("classic");
    const perLayer = PARTS * FACES * VERTICES_PER_FACE;
    expect(mesh.inner).toBe(perLayer);
    expect(mesh.all).toBe(perLayer * 2);
    expect(mesh.vertices.length).toBe(mesh.all * FLOATS_PER_VERTEX);
  });

  it("puts the face of the head on its front", () => {
    const [x, y, z, u, v, ...rest] = vertexAt(meshOf("classic").vertices, 0);
    expect([x, y, z]).toEqual([-4, 32, 4]);
    expect([u, v]).toEqual([8, 8]);
    expect(rest.slice(0, 3)).toEqual([0, 0, 1]);
  });

  it("makes the outer layer of the head half a pixel larger", () => {
    const mesh = meshOf("classic");
    const [x, y, z, u, v] = vertexAt(mesh.vertices, mesh.inner);
    expect([x, y, z]).toEqual([-4.5, 32.5, 4.5]);
    expect([u, v]).toEqual([40, 8]);
  });

  it("tells every corner of a face the middles of the pixels at its rim", () => {
    const mesh = meshOf("classic");
    for (const index of [0, 1, 2, 5]) {
      expect(vertexAt(mesh.vertices, index).slice(8)).toEqual([
        8.5, 8.5, 15.5, 15.5,
      ]);
    }
  });
});

describe("the front of a player", () => {
  it("is the body pieces followed by the outer ones, inside the view", () => {
    const front = frontOf("slim");
    expect(front).toHaveLength(PARTS * 2);
    expect(front[0]).toEqual({ from: [8, 8, 8, 8], to: [6, 2, 8, 8] });
    expect(front[2]).toEqual({ from: [44, 20, 3, 12], to: [3, 10, 3, 12] });
    expect(front[PARTS]).toEqual({
      from: [40, 8, 8, 8],
      to: [5.5, 1.5, 9, 9],
    });
    for (const { to } of front) {
      expect(to[0]).toBeGreaterThanOrEqual(0);
      expect(to[0] + to[2]).toBeLessThanOrEqual(VIEW.width);
      expect(to[1] + to[3]).toBeLessThanOrEqual(VIEW.height);
    }
  });
});

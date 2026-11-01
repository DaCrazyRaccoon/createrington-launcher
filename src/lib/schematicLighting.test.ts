import { describe, expect, it } from "vitest";
import { vec3 } from "gl-matrix";
import { Vector } from "deepslate/math";
import { Mesh, Quad, type Resources } from "deepslate/render";
import {
  SUN,
  occludeMesh,
  shadowMapSize,
  soakedWater,
  sunFrame,
  type Extent,
  type OpaqueAt,
} from "./schematicLighting";

function face(points: [number, number, number][]): Quad {
  const [a, b, c, d] = points.map(([x, y, z]) => new Vector(x, y, z));
  const quad = Quad.fromPoints(a, b, c, d);
  const normal = quad.normal();
  quad.forEach((vertex) => (vertex.normal = normal));
  return quad;
}

function topFace(y: number): Quad {
  return face([
    [0, y, 0],
    [0, y, 1],
    [1, y, 1],
    [1, y, 0],
  ]);
}

function shades(quad: Quad): number[] {
  return quad.vertices().map((vertex) => vertex.normal?.length() ?? NaN);
}

function solidAt(...blocks: [number, number, number][]): OpaqueAt {
  const set = new Set(blocks.map((block) => block.join(",")));
  return (x, y, z) => set.has(`${x},${y},${z}`);
}

describe("occludeMesh", () => {
  it("leaves a face in the open at full brightness", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], () => false);
    expect(shades(quad)).toEqual([1, 1, 1, 1]);
  });

  it("darkens the corners next to a block beside the face", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], solidAt([1, 1, 0]));
    const [west0, west1, east1, east0] = shades(quad);
    expect(west0).toBe(1);
    expect(west1).toBe(1);
    expect(east1).toBeCloseTo(0.8);
    expect(east0).toBeCloseTo(0.8);
  });

  it("treats a corner walled on both sides as blocked and lands at 0.4", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], solidAt([1, 1, 0], [0, 1, -1]));
    const [, , , east0] = shades(quad);
    expect(east0).toBeCloseTo(0.4);
  });

  it("reads the block's own row for a face that is not on its boundary", () => {
    const slabTop = topFace(0.5);
    occludeMesh(new Mesh([slabTop]), [0, 0, 0], solidAt([1, 0, 0]));
    const [west0, , east1] = shades(slabTop);
    expect(west0).toBe(1);
    expect(east1).toBeCloseTo(0.8);
  });

  it("leaves a quad that is not axis aligned alone", () => {
    const diagonal = face([
      [0, 0, 0],
      [0, 1, 0],
      [1, 1, 1],
      [1, 0, 1],
    ]);
    occludeMesh(new Mesh([diagonal]), [0, 0, 0], () => true);
    expect(shades(diagonal).every((shade) => Math.abs(shade - 1) < 1e-9)).toBe(
      true,
    );
  });

  it("keeps the normal's direction", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], solidAt([1, 1, 0]));
    for (const vertex of quad.vertices()) {
      const normal = vertex.normal?.normalize().components() ?? [];
      expect(normal[1]).toBeCloseTo(1);
    }
  });
});

const ATLAS = {
  getTextureUV: () => [0, 0, 1, 1],
  getPixelSize: () => 1 / 16,
} as unknown as Resources;

function bounds(mesh: Mesh): { low: number[]; high: number[] } {
  const points = mesh.quads.flatMap((quad) =>
    quad.vertices().map((vertex) => vertex.pos.components()),
  );
  return {
    low: [0, 1, 2].map((axis) => Math.min(...points.map((p) => p[axis]))),
    high: [0, 1, 2].map((axis) => Math.max(...points.map((p) => p[axis]))),
  };
}

describe("soakedWater", () => {
  const dry = () => false;

  it("draws all six faces a little inside the block, the top below it", () => {
    const water = soakedWater([4, 2, 7], ATLAS, dry, dry);
    expect(water.quads).toHaveLength(6);
    const { low, high } = bounds(water);
    for (const axis of [0, 1, 2]) {
      expect(low[axis]).toBeGreaterThan(0);
      expect(low[axis]).toBeLessThan(1 / 32);
    }
    expect(high[0]).toBeGreaterThan(1 - 1 / 32);
    expect(high[0]).toBeLessThan(1);
    expect(high[1]).toBeCloseTo(14.2 / 16);
  });

  it("leaves out the faces toward water and full blocks and reaches them", () => {
    const water = soakedWater(
      [4, 2, 7],
      ATLAS,
      solidAt([4, 3, 7], [5, 2, 7]),
      solidAt([4, 1, 7]),
    );
    expect(water.quads).toHaveLength(3);
    const { low, high } = bounds(water);
    expect(high[1]).toBe(1);
    expect(low[1]).toBe(0);
    expect(high[0]).toBe(1);
    expect(low[0]).toBeGreaterThan(0);
  });
});

describe("sunFrame", () => {
  const extent: Extent = { low: [0, 0, 0], high: [20, 8, 12] };

  it("maps every corner of the extent inside the shadow map's clip cube", () => {
    const frame = sunFrame(extent, 1024);
    for (const x of [0, 20]) {
      for (const y of [0, 8]) {
        for (const z of [0, 12]) {
          const clip = vec3.transformMat4(
            vec3.create(),
            [x, y, z],
            frame.matrix,
          );
          for (const part of clip) {
            expect(part).toBeGreaterThan(-1);
            expect(part).toBeLessThan(1);
          }
        }
      }
    }
  });

  it("looks along the sun so a point toward the sun lands nearer", () => {
    const frame = sunFrame(extent, 1024);
    const center: [number, number, number] = [10, 4, 6];
    const nearer = vec3.scaleAndAdd(vec3.create(), center, SUN, 2);
    const depthAt = (point: vec3) =>
      vec3.transformMat4(vec3.create(), point, frame.matrix)[2];
    expect(depthAt(nearer)).toBeLessThan(depthAt(center));
  });

  it("spans the extent with its texels", () => {
    const frame = sunFrame(extent, 1024);
    expect(frame.texel).toBeGreaterThan(0.012);
    expect(frame.texel).toBeLessThan(0.03);
  });
});

describe("shadowMapSize", () => {
  it("gives a small build the smallest map and a big one a bigger power of two", () => {
    expect(shadowMapSize({ low: [0, 0, 0], high: [10, 10, 10] }, 16384)).toBe(
      512,
    );
    expect(shadowMapSize({ low: [0, 0, 0], high: [120, 40, 100] }, 16384)).toBe(
      2048,
    );
  });

  it("never asks for more than the GPU allows", () => {
    expect(shadowMapSize({ low: [0, 0, 0], high: [500, 100, 500] }, 1024)).toBe(
      1024,
    );
  });
});

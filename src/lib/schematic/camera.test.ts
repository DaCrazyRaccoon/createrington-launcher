import { describe, expect, it } from "vitest";
import { vec3 } from "gl-matrix";
import type { SchematicView, SubLevel } from "../schematics";
import type { Box } from "./walking";
import {
  approach,
  boundsOf,
  castRay,
  rayOf,
  farOf,
  headingsOf,
  lookDirection,
  takeOff,
  viewMatrix,
  type Orbit,
} from "./camera";

const ORBIT: Orbit = { kind: "orbit", yaw: 0.75, pitch: 0.5, distance: 20 };
const CENTER: [number, number, number] = [8, 4, 16];

function close(a: number[], b: number[]) {
  for (const [at, value] of a.entries()) {
    expect(value).toBeCloseTo(b[at], 4);
  }
}

describe("lookDirection", () => {
  it("looks down negative z before any turn and down the pitch", () => {
    close(lookDirection({ yaw: 0, pitch: 0 }), [0, 0, -1]);
    const down = lookDirection({ yaw: 0, pitch: Math.PI / 2 });
    close(down, [0, -1, 0]);
    close(lookDirection({ yaw: Math.PI / 2, pitch: 0 }), [1, 0, 0]);
  });
});

describe("headingsOf", () => {
  it("stays level and keeps right at a quarter turn from forward", () => {
    for (const yaw of [0, 0.75, 2, -1.3]) {
      const { forward, right } = headingsOf({ yaw });
      expect(forward[1]).toBe(0);
      expect(right[1]).toBe(0);
      expect(Math.hypot(...forward)).toBeCloseTo(1, 9);
      expect(forward[0] * right[0] + forward[2] * right[2]).toBeCloseTo(0, 9);
      const turned = headingsOf({ yaw: yaw + Math.PI / 2 });
      close(turned.forward, right);
    }
  });
});

describe("takeOff", () => {
  it("starts the flight where the orbit camera's eye was, showing the same picture", () => {
    const flight = takeOff(ORBIT, CENTER);
    const fromOrbit = viewMatrix(ORBIT, CENTER);
    const fromFlight = viewMatrix(flight, CENTER);
    close([...fromFlight], [...fromOrbit]);
    const toCenter = vec3.sub(vec3.create(), CENTER, flight.position);
    expect(vec3.length(toCenter)).toBeCloseTo(ORBIT.distance, 6);
    close([...vec3.normalize(vec3.create(), toCenter)], lookDirection(ORBIT));
  });
});

describe("approach", () => {
  it("closes most of the gap after a few time constants and never overshoots", () => {
    expect(approach(0, 10, 0, 0.1)).toBe(0);
    expect(approach(0, 10, 0.1, 0.1)).toBeCloseTo(10 * (1 - Math.exp(-1)), 9);
    expect(approach(0, 10, 1, 0.1)).toBeLessThanOrEqual(10);
    expect(approach(0, 10, 1, 0.1)).toBeGreaterThan(9.99);
    expect(approach(10, 0, 0.3, 0.1)).toBeCloseTo(10 * Math.exp(-3), 9);
  });
});

describe("farOf", () => {
  it("grows with the orbit distance and stays put in flight", () => {
    expect(farOf(ORBIT)).toBe(500);
    expect(farOf({ ...ORBIT, distance: 200 })).toBe(800);
    expect(farOf(takeOff(ORBIT, CENTER))).toBe(500);
  });
});

describe("rayOf", () => {
  it("starts at the eye and looks along the camera through the middle", () => {
    const ray = rayOf(ORBIT, CENTER, 800, 600, 400, 300);
    close(ray.origin, takeOff(ORBIT, CENTER).position);
    close(ray.direction, lookDirection(ORBIT));
  });

  it("leans to the camera's right for a point right of the middle", () => {
    const ray = rayOf(ORBIT, CENTER, 800, 600, 700, 300);
    const right = headingsOf(ORBIT).right;
    expect(vec3.dot(ray.direction, right)).toBeGreaterThan(0.2);
    expect(vec3.dot(ray.direction, lookDirection(ORBIT))).toBeGreaterThan(0.5);
  });
});

describe("castRay", () => {
  const size: [number, number, number] = [8, 8, 8];
  const cube: Box = { min: [0, 0, 0], max: [1, 1, 1] };
  const slab: Box = { min: [0, 0, 0], max: [1, 0.5, 1] };

  it("finds the first filled cell along a ray that starts outside", () => {
    const filled = new Set(["5,2,2", "3,2,2"]);
    const hit = castRay(
      { origin: [-3, 2.5, 2.5], direction: [1, 0, 0] },
      size,
      100,
      (x, y, z) => (filled.has(`${x},${y},${z}`) ? [cube] : []),
    );
    expect(hit?.cell).toEqual([3, 2, 2]);
    expect(hit?.distance).toBeCloseTo(6, 6);
  });

  it("passes over a slab's empty half and hits the block behind it", () => {
    const hit = castRay(
      { origin: [-3, 2.75, 2.5], direction: [1, 0, 0] },
      size,
      100,
      (x, y, z) => {
        if (x === 3 && y === 2 && z === 2) return [slab];
        if (x === 6 && y === 2 && z === 2) return [cube];
        return [];
      },
    );
    expect(hit?.cell).toEqual([6, 2, 2]);
    expect(hit?.distance).toBeCloseTo(9, 6);
  });

  it("answers nothing when the ray misses the grid or every cell is empty", () => {
    const miss = castRay(
      { origin: [-3, 20, 2.5], direction: [1, 0, 0] },
      size,
      100,
      () => [cube],
    );
    expect(miss).toBeNull();
    const empty = castRay(
      { origin: [4, 4, -3], direction: [0, 0, 1] },
      size,
      100,
      () => [],
    );
    expect(empty).toBeNull();
  });

  it("works from inside the grid and along a diagonal", () => {
    const hit = castRay(
      {
        origin: [1.5, 1.5, 1.5],
        direction: vec3.normalize(vec3.create(), [1, 1, 1]) as [
          number,
          number,
          number,
        ],
      },
      size,
      100,
      (x, y, z) => (x === 4 && y === 4 && z === 4 ? [cube] : []),
    );
    expect(hit?.cell).toEqual([4, 4, 4]);
    expect(hit?.distance).toBeCloseTo(Math.hypot(2.5, 2.5, 2.5), 6);
  });
});

describe("boundsOf", () => {
  const view = {
    size: [4, 3, 2],
    blocks: [1, 0, 0, 0, 2, 1, 1, 0],
    subLevels: [],
  } as unknown as SchematicView;
  const quarterTurn: SubLevel = {
    size: [2, 1, 1],
    blocks: [0, 0, 0, 0],
    position: [3, 2, 1],
    orientation: [0, Math.SQRT1_2, 0, Math.SQRT1_2],
  };

  it("spans the blocks, and the whole size when there are none", () => {
    expect(boundsOf(view)).toEqual({ low: [1, 0, 0], high: [3, 2, 2] });
    expect(boundsOf({ ...view, blocks: [] })).toEqual({
      low: [0, 0, 0],
      high: [4, 3, 2],
    });
  });

  it("reaches around a sub-level as the file turns it, not one without blocks", () => {
    const { low, high } = boundsOf({ ...view, subLevels: [quarterTurn] });
    close(low, [1, 0, -1]);
    close(high, [4, 3, 2]);
    const empty = { ...quarterTurn, blocks: [] };
    expect(boundsOf({ ...view, subLevels: [empty] })).toEqual(boundsOf(view));
  });
});

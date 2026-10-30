import { describe, expect, it } from "vitest";
import { vec3 } from "gl-matrix";
import {
  approach,
  farOf,
  headingsOf,
  lookDirection,
  takeOff,
  viewMatrix,
  type Orbit,
} from "./schematicScene";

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

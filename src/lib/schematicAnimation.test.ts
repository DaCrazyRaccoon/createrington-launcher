import { describe, expect, it } from "vitest";
import {
  ALL_SHOWN,
  appearTimes,
  durationOf,
  frameOf,
  isLayered,
  playbackLabel,
  spanOf,
  standing,
  sunAt,
  type AnimatedBlock,
} from "./schematicAnimation";

const SIZE: [number, number, number] = [4, 3, 4];

function cube(): AnimatedBlock[] {
  const blocks: AnimatedBlock[] = [];
  for (let y = 0; y < 3; y++) {
    for (let x = 0; x < 4; x++) {
      for (let z = 0; z < 4; z++) {
        blocks.push({ x, y, z, material: x < 2 ? 0 : 1 });
      }
    }
  }
  return blocks;
}

function firstAndLast(times: Float32Array): [number, number] {
  let first = 0;
  let last = 0;
  times.forEach((time, index) => {
    if (time < times[first]) first = index;
    if (time > times[last]) last = index;
  });
  return [first, last];
}

describe("appearTimes", () => {
  it("builds layer by layer from the bottom and lands the last block at 1", () => {
    const blocks = cube();
    const times = appearTimes("layers", blocks, SIZE);
    const span = spanOf("layers", blocks.length);
    expect(Math.min(...times)).toBe(0);
    expect(Math.max(...times)).toBeCloseTo(1 - span);
    const highestOfLayer = (y: number) =>
      Math.max(
        ...blocks.flatMap((block, at) => (block.y === y ? [times[at]] : [])),
      );
    const lowestOfLayer = (y: number) =>
      Math.min(
        ...blocks.flatMap((block, at) => (block.y === y ? [times[at]] : [])),
      );
    expect(highestOfLayer(0)).toBeLessThan(lowestOfLayer(1));
    expect(highestOfLayer(1)).toBeLessThan(lowestOfLayer(2));
  });

  it("prints rows in a snake like the schematicannon", () => {
    const blocks = cube();
    const times = appearTimes("cannon", blocks, SIZE);
    const at = (x: number, y: number, z: number) =>
      times[blocks.findIndex((b) => b.x === x && b.y === y && b.z === z)];
    expect(at(0, 0, 0)).toBeLessThan(at(3, 0, 0));
    expect(at(3, 0, 0)).toBeLessThan(at(3, 0, 1));
    expect(at(3, 0, 1)).toBeLessThan(at(0, 0, 1));
  });

  it("lays the most used material first", () => {
    const blocks = cube().map((block) => ({
      ...block,
      material: block.x === 0 ? 0 : 1,
    }));
    const times = appearTimes("material", blocks, SIZE);
    const [first, last] = firstAndLast(times);
    expect(blocks[first].material).toBe(1);
    expect(blocks[last].material).toBe(0);
  });

  it("ripples out from the centre", () => {
    const blocks = cube();
    const times = appearTimes("ripple", blocks, SIZE);
    const [first, last] = firstAndLast(times);
    expect([1, 2]).toContain(blocks[first].x);
    expect([0, 3]).toContain(blocks[last].x);
  });

  it("gives every block its own time, the same on every call", () => {
    const blocks = cube();
    const times = appearTimes("scatter", blocks, SIZE);
    expect(new Set(times).size).toBe(blocks.length);
    expect(appearTimes("scatter", blocks, SIZE)).toEqual(times);
  });

  it("answers nothing for an empty schematic", () => {
    expect(appearTimes("layers", [], SIZE)).toHaveLength(0);
  });
});

describe("frameOf", () => {
  it("builds forward, takes apart backward and leaves the rest whole", () => {
    expect(frameOf("layers", 0.25).build).toBe(0.25);
    expect(frameOf("apart", 0.25).build).toBe(0.75);
    expect(frameOf("exploded", 0.5).build).toBe(ALL_SHOWN.build);
    expect(frameOf("sun", 0.3).sun).toBe(0.3);
  });

  it("moves the blocks apart and back together, whole at both ends", () => {
    expect(frameOf("exploded", 0).explode).toBe(0);
    expect(frameOf("exploded", 0.5).explode).toBeCloseTo(1);
    expect(frameOf("exploded", 1).explode).toBe(0);
  });

  it("keeps the timeline between 0 and 1", () => {
    expect(frameOf("layers", -1).build).toBe(0);
    expect(frameOf("layers", 3).build).toBe(1);
  });
});

describe("timing", () => {
  it("runs a build between 6 and 45 seconds", () => {
    expect(durationOf("layers", 10)).toBe(6);
    expect(durationOf("layers", 1000)).toBe(12);
    expect(durationOf("ripple", 100000)).toBe(45);
    expect(isLayered("cannon")).toBe(true);
    expect(isLayered("ripple")).toBe(false);
  });

  it("stands a block once the build passes its time", () => {
    expect(standing(0.2, 0.3)).toBe(true);
    expect(standing(0.4, 0.3)).toBe(false);
  });
});

describe("playbackLabel", () => {
  const standing = { built: 1234, total: 5678, layer: 7, layers: 15 };

  it("names the layer, the blocks, the time of day or the share", () => {
    expect(playbackLabel("layers", 0.4, standing)).toBe("Layer 7 / 15");
    expect(playbackLabel("ripple", 0.4, standing)).toBe("1,234 / 5,678");
    expect(playbackLabel("sun", 0, null)).toBe("06:00");
    expect(playbackLabel("sun", 0.5, null)).toBe("12:00");
    expect(playbackLabel("exploded", 0.48, null)).toBe("48%");
  });
});

describe("sunAt", () => {
  it("rises low in the east, stands high at noon and sets in the west", () => {
    const [riseX, riseY] = sunAt(0);
    const [, noonY] = sunAt(0.5);
    const [setX, setY] = sunAt(1);
    expect(riseX).toBeGreaterThan(0);
    expect(setX).toBeLessThan(0);
    expect(noonY).toBeGreaterThan(riseY);
    expect(noonY).toBeGreaterThan(setY);
    expect(Math.hypot(...sunAt(0.3))).toBeCloseTo(1);
  });
});

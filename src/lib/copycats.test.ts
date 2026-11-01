import { describe, expect, it } from "vitest";
import { Identifier } from "deepslate/core";
import {
  BlockDefinition,
  BlockModel,
  Cull,
  type Resources,
} from "deepslate/render";
import { assembleCopycat, isCopycat } from "./copycats";
import type { PaletteBlock } from "./generated/PaletteBlock";

const STONE = new BlockDefinition(
  { "": { model: "minecraft:block/stone" } },
  undefined,
);
const CUBE = BlockModel.fromJson({
  textures: { all: "minecraft:block/stone" },
  elements: [
    {
      from: [0, 0, 0],
      to: [16, 16, 16],
      faces: {
        down: { texture: "#all" },
        up: { texture: "#all" },
        north: { texture: "#all" },
        south: { texture: "#all" },
        west: { texture: "#all" },
        east: { texture: "#all" },
      },
    },
  ],
});

const RESOURCES = {
  getBlockDefinition: (id: Identifier) =>
    id.toString() === "minecraft:stone" ? STONE : null,
  getBlockModel: (id: Identifier) =>
    id.toString() === "minecraft:block/stone" ? CUBE : null,
  getTextureUV: () => [0, 0, 0.5, 0.5] as [number, number, number, number],
  getTextureAtlas: () => ({}) as ImageData,
  getPixelSize: () => 1 / 32,
  getBlockFlags: () => null,
  getBlockProperties: () => null,
  getDefaultBlockProperties: () => null,
} as unknown as Resources;

function copycat(
  name: string,
  properties: Record<string, string>,
  materials: Record<string, string> = { material: "minecraft:stone" },
): PaletteBlock {
  return {
    name,
    properties,
    materials: Object.fromEntries(
      Object.entries(materials).map(([part, block]) => [
        part,
        { name: block, properties: {} },
      ]),
    ),
    parts: [],
    swappedTextures: {},
  };
}

function corners(block: PaletteBlock, hidden: Cull = Cull.none()) {
  const quads = assembleCopycat(block, RESOURCES, hidden).quads;
  const points = quads.flatMap((quad) => quad.vertices().map((v) => v.pos));
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (const point of points) {
    for (const [axis, value] of point.components().entries()) {
      low[axis] = Math.min(low[axis], value);
      high[axis] = Math.max(high[axis], value);
    }
  }
  return { quads, low, high };
}

describe("isCopycat", () => {
  it("is true for a known kind with a material", () => {
    expect(isCopycat(copycat("copycats:copycat_slab", {}))).toBe(true);
    expect(isCopycat(copycat("copycats:copycat_slab", {}, {}))).toBe(false);
    expect(isCopycat(copycat("minecraft:stone", {}))).toBe(false);
  });
});

describe("assembleCopycat", () => {
  it("builds a bottom slab from the lower and the upper quarter of the material", () => {
    const { quads, low, high } = corners(
      copycat(
        "copycats:copycat_slab",
        { type: "bottom", axis: "y" },
        {
          bottom: "minecraft:stone",
        },
      ),
    );
    expect(quads).toHaveLength(10);
    expect(low).toEqual([0, 0, 0]);
    expect(high).toEqual([1, 0.5, 1]);
    const top = quads.find((quad) =>
      quad.vertices().every((v) => v.pos.y === 0.5),
    );
    expect(top).toBeDefined();
    const values = top?.vertices().flatMap((v) => v.texture ?? []) ?? [];
    expect(values.every((value) => value === 0 || value === 0.5)).toBe(true);
    expect(values).toContain(0.5);
  });

  it("leaves out the part of a slab that holds no material", () => {
    const { quads } = corners(
      copycat(
        "copycats:copycat_slab",
        { type: "bottom", axis: "y" },
        {
          top: "minecraft:stone",
        },
      ),
    );
    expect(quads).toHaveLength(0);
  });

  it("turns a layer with its facing", () => {
    const { low, high } = corners(
      copycat("copycats:copycat_layer", { facing: "east", layers: "4" }),
    );
    expect(low).toEqual([0, 0, 0]);
    expect(high).toEqual([0.5, 1, 1]);
    const down = corners(
      copycat("copycats:copycat_layer", { facing: "down", layers: "2" }),
    );
    expect(down.low[1]).toBe(0.75);
    expect(down.high[1]).toBe(1);
  });

  it("slopes a cube down to its thin edge", () => {
    const { quads } = corners(
      copycat("copycats:copycat_slope", { facing: "south", half: "bottom" }),
    );
    expect(quads).toHaveLength(5);
    for (const quad of quads) {
      for (const v of quad.vertices()) {
        expect(v.pos.y).toBeLessThanOrEqual(v.pos.z + 0.01);
      }
    }
  });

  it("hides a face that lies against an opaque neighbour", () => {
    const open = corners(
      copycat(
        "copycats:copycat_slab",
        { type: "bottom", axis: "y" },
        {
          bottom: "minecraft:stone",
        },
      ),
    );
    const against = corners(
      copycat(
        "copycats:copycat_slab",
        { type: "bottom", axis: "y" },
        {
          bottom: "minecraft:stone",
        },
      ),
      { down: true },
    );
    expect(against.quads).toHaveLength(open.quads.length - 1);
  });

  it("draws the whole material for a copycat of the same kind", () => {
    const { quads } = corners(
      copycat(
        "copycats:copycat_wall",
        { up: "true" },
        {
          material: "minecraft:stone",
        },
      ),
    );
    const whole = corners(
      copycat(
        "copycats:copycat_wall",
        { up: "true" },
        {
          material: "minecraft:stone_wall",
        },
      ),
    );
    expect(quads.length).toBeGreaterThan(0);
    expect(whole.quads).toHaveLength(0);
  });

  it("draws nothing for a kind it does not know", () => {
    expect(
      assembleCopycat(
        copycat("copycats:copycat_pane", {}),
        RESOURCES,
        Cull.none(),
      ).quads,
    ).toHaveLength(0);
  });
});

import { describe, expect, it } from "vitest";
import { Identifier } from "deepslate/core";
import {
  BlockDefinition,
  BlockModel,
  Cull,
  type Resources,
} from "deepslate/render";
import { assembleCopycat, copycatStateName, isCopycat } from ".";
import type { PaletteBlock } from "../../generated/PaletteBlock";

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
    listedAs: null,
    parts: [],
    swappedTextures: {},
    shift: null,
    partsOnly: false,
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

describe("copycatStateName", () => {
  it("names a copycat apart from its block so its own model is not drawn under the copy", () => {
    const translucent = new Set(["minecraft:glass"]);
    expect(
      copycatStateName(
        copycat("railways:copycat_headstock", { facing: "north" }),
        translucent,
      ),
    ).toBe("railways:copycat_headstock/copycat");
    expect(
      copycatStateName(
        copycat("copycats:copycat_slab", {}, { bottom: "minecraft:glass" }),
        translucent,
      ),
    ).toBe("copycats:copycat_slab/translucent");
    expect(
      copycatStateName(
        copycat("railways:copycat_headstock", {}, {}),
        translucent,
      ),
    ).toBe("railways:copycat_headstock");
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

  it("draws only the bytes that are switched on, each from its own material", () => {
    const { low, high } = corners(
      copycat(
        "copycats:copycat_byte",
        { bottom_southeast: "true", top_northwest: "false" },
        {
          bottom_southeast: "minecraft:stone",
          top_northwest: "minecraft:stone",
        },
      ),
    );
    expect(low).toEqual([0.5, 0, 0.5]);
    expect(high).toEqual([1, 0.5, 1]);
  });

  it("builds a corner slice in the corner its facing turns it to", () => {
    const { low, high } = corners(
      copycat("copycats:copycat_corner_slice", {
        facing: "south",
        half: "bottom",
        layers: "1",
      }),
    );
    expect(low).toEqual([0.875, 0, 0.875]);
    expect(high).toEqual([1, 0.125, 1]);
  });

  it("builds a vertical half layer as a full height strip half a block wide", () => {
    const { low, high } = corners(
      copycat(
        "copycats:copycat_vertical_half_layer",
        { facing: "south", positive_layers: "1", negative_layers: "0" },
        { positive_layers: "minecraft:stone" },
      ),
    );
    const size = high.map((value, axis) => value - low[axis]);
    expect(size[1]).toBe(1);
    expect([size[0], size[2]].sort()).toEqual([0.125, 0.5]);
  });

  it("draws a headstock's own model without its copycat base and a plate of the material", () => {
    const uv: Record<string, [number, number, number, number]> = {
      "minecraft:block/stone": [0, 0, 0.5, 0.5],
      "create:block/copycat_base": [0.5, 0, 1, 0.5],
      "railways:block/buffer": [0, 0.5, 0.5, 1],
    };
    const faces = (texture: string) =>
      Object.fromEntries(
        ["down", "up", "north", "south", "west", "east"].map((face) => [
          face,
          { texture },
        ]),
      );
    const headstockModel = BlockModel.fromJson({
      textures: {
        base: "create:block/copycat_base",
        buffer: "railways:block/buffer",
      },
      elements: [
        { from: [0, 4, 13], to: [16, 16, 16], faces: faces("#base") },
        { from: [3, 6, 10], to: [6, 9, 13], faces: faces("#buffer") },
      ],
    });
    const headstock = new BlockDefinition(
      { "": { model: "railways:block/headstock" } },
      undefined,
    );
    const resources = {
      ...RESOURCES,
      getBlockDefinition: (id: Identifier) =>
        id.toString() === "railways:copycat_headstock"
          ? headstock
          : RESOURCES.getBlockDefinition(id),
      getBlockModel: (id: Identifier) =>
        id.toString() === "railways:block/headstock"
          ? headstockModel
          : RESOURCES.getBlockModel(id),
      getTextureUV: (id: Identifier) => uv[id.toString()],
    } as Resources;
    const drawn = (facing: string, upsideDown: string) =>
      assembleCopycat(
        copycat("railways:copycat_headstock", {
          facing,
          style: "buffer",
          upside_down: upsideDown,
        }),
        resources,
        Cull.none(),
      ).quads;
    const quads = drawn("north", "false");
    const region = (quad: (typeof quads)[number]) =>
      (quad.vertices()[0].textureLimit?.[1] ?? 0) >= 0.5 ? "buffer" : "other";
    const plateOf = (all: typeof quads) => {
      const points = all
        .filter((quad) => region(quad) === "other")
        .flatMap((quad) => quad.vertices().map((v) => v.pos));
      const axis = (pick: (p: (typeof points)[number]) => number) => [
        Math.min(...points.map(pick)),
        Math.max(...points.map(pick)),
      ];
      return { x: axis((p) => p.x), y: axis((p) => p.y), z: axis((p) => p.z) };
    };
    const limits = quads.map((quad) => quad.vertices()[0].textureLimit ?? []);
    expect(limits.some((limit) => limit[0] >= 0.5)).toBe(false);
    expect(quads.filter((quad) => region(quad) === "buffer")).toHaveLength(6);
    const north = plateOf(quads);
    expect(north.y[0]).toBeCloseTo(0.25);
    expect(north.y[1]).toBeCloseTo(1);
    expect(north.z[0]).toBeCloseTo(13 / 16);
    expect(north.z[1]).toBeCloseTo(1);
    const east = plateOf(drawn("east", "true"));
    expect(east.x[0]).toBeCloseTo(0);
    expect(east.x[1]).toBeCloseTo(3 / 16);
    expect(east.y[0]).toBeCloseTo(0);
    expect(east.y[1]).toBeCloseTo(0.75);
  });
});

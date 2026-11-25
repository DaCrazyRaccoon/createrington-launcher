import { describe, expect, it } from "vitest";
import { mat4 } from "gl-matrix";
import type { Identifier } from "deepslate/core";
import { BlockDefinition, BlockModel, type Resources } from "deepslate/render";
import type { PaletteBlock } from "../generated/PaletteBlock";
import { blockShapes } from "./shapes";
import { WHOLE_BLOCK, type Box } from "./vectors";

const FACES = Object.fromEntries(
  ["down", "up", "north", "south", "west", "east"].map((face) => [
    face,
    { texture: "#all" },
  ]),
);

function model(...elements: { from: number[]; to: number[] }[]): BlockModel {
  return BlockModel.fromJson({
    textures: { all: "minecraft:block/stone" },
    elements: elements.map((element) => ({ ...element, faces: FACES })),
  });
}

const DEFINITIONS: Record<string, BlockDefinition> = {
  "minecraft:stone": new BlockDefinition(
    { "": { model: "minecraft:block/stone" } },
    undefined,
  ),
  "minecraft:oak_slab": new BlockDefinition(
    {
      "type=bottom": { model: "minecraft:block/slab" },
      "type=top": { model: "minecraft:block/slab", x: 180 },
    },
    undefined,
  ),
  "minecraft:oak_stairs": new BlockDefinition(
    {
      "facing=east": { model: "minecraft:block/stairs" },
      "facing=south": { model: "minecraft:block/stairs", y: 90 },
    },
    undefined,
  ),
  "minecraft:glass_pane": new BlockDefinition(
    { "": { model: "minecraft:block/pane" } },
    undefined,
  ),
  "create:shaft": new BlockDefinition(
    { "": { model: "create:block/missing" } },
    undefined,
  ),
  "minecraft:oak_sign": new BlockDefinition(
    { "": { model: "minecraft:block/stone" } },
    undefined,
  ),
};

const MODELS: Record<string, BlockModel> = {
  "minecraft:block/stone": model({ from: [0, 0, 0], to: [16, 16, 16] }),
  "minecraft:block/slab": model({ from: [0, 0, 0], to: [16, 8, 16] }),
  "minecraft:block/stairs": model(
    { from: [0, 0, 0], to: [16, 8, 16] },
    { from: [8, 8, 0], to: [16, 16, 16] },
  ),
  "minecraft:block/pane": model(
    { from: [7, 0, 0], to: [9, 16, 16] },
    { from: [0, 0, 8], to: [16, 16, 8.25] },
  ),
  "create:block/wheel": model({ from: [-8, 4, 4], to: [24, 12, 12] }),
  "create:block/sticker": model({ from: [0, 15.75, 0], to: [16, 16, 16] }),
};

const RESOURCES = {
  getBlockDefinition: (id: Identifier) => DEFINITIONS[id.toString()] ?? null,
  getBlockModel: (id: Identifier) => MODELS[id.toString()] ?? null,
  getTextureUV: () => [0, 0, 0.5, 0.5] as [number, number, number, number],
  getTextureAtlas: () => ({}) as ImageData,
  getPixelSize: () => 1 / 32,
  getBlockFlags: () => null,
  getBlockProperties: () => null,
  getDefaultBlockProperties: () => null,
} as unknown as Resources;

function block(
  name: string,
  properties: Record<string, string> = {},
): PaletteBlock {
  return {
    name,
    properties,
    materials: {},
    listedAs: name,
    parts: [],
    swappedTextures: {},
    shift: null,
    partsOnly: false,
  };
}

function rounded(boxes: Box[]): Box[] {
  const round = (value: number) => Math.round(value * 1e6) / 1e6 + 0;
  return boxes.map(({ min, max }) => ({
    min: [round(min[0]), round(min[1]), round(min[2])],
    max: [round(max[0]), round(max[1]), round(max[2])],
  }));
}

describe("blockShapes", () => {
  it("gives a box per element of the block's model, in blocks", () => {
    expect(
      rounded(
        blockShapes(
          block("minecraft:oak_stairs", { facing: "east" }),
          RESOURCES,
        ),
      ),
    ).toEqual([
      { min: [0, 0, 0], max: [1, 0.5, 1] },
      { min: [0.5, 0.5, 0], max: [1, 1, 1] },
    ]);
  });

  it("turns the boxes as the variant turns the model", () => {
    expect(
      rounded(
        blockShapes(block("minecraft:oak_slab", { type: "top" }), RESOURCES),
      ),
    ).toEqual([{ min: [0, 0.5, 0], max: [1, 1, 1] }]);
    const south = rounded(
      blockShapes(
        block("minecraft:oak_stairs", { facing: "south" }),
        RESOURCES,
      ),
    );
    expect(south[0]).toEqual({ min: [0, 0, 0], max: [1, 0.5, 1] });
    expect(south[1]).toEqual({ min: [0, 0.5, 0.5], max: [1, 1, 1] });
  });

  it("leaves out an element too thin to stand on or bump into", () => {
    expect(
      rounded(blockShapes(block("minecraft:glass_pane"), RESOURCES)),
    ).toEqual([{ min: [0.4375, 0, 0], max: [0.5625, 1, 1] }]);
  });

  it("lets the walker through plants, signs and other blocks without a body", () => {
    expect(blockShapes(block("minecraft:oak_sign"), RESOURCES)).toEqual([]);
    expect(blockShapes(block("minecraft:tall_grass"), RESOURCES)).toEqual([]);
    expect(blockShapes(block("minecraft:water"), RESOURCES)).toEqual([]);
    expect(blockShapes(block("minecraft:redstone_wire"), RESOURCES)).toEqual(
      [],
    );
  });

  it("takes a block it knows nothing about for a whole block", () => {
    expect(blockShapes(block("mystery:machine"), RESOURCES)).toEqual([
      WHOLE_BLOCK,
    ]);
    expect(blockShapes(block("create:shaft"), RESOURCES)).toEqual([
      WHOLE_BLOCK,
    ]);
    expect(
      blockShapes(block("minecraft:oak_slab", { type: "double" }), RESOURCES),
    ).toEqual([WHOLE_BLOCK]);
  });

  it("adds the parts a mod draws in code, cut to the block they belong to", () => {
    const identity = Array.from(mat4.create());
    const sixteenth = Array.from(
      mat4.fromScaling(mat4.create(), [1 / 16, 1 / 16, 1 / 16]),
    );
    const withWheel: PaletteBlock = {
      ...block("create:shaft"),
      parts: [
        { model: "create:block/wheel", transform: identity },
        { model: "create:block/sticker", transform: identity },
        { model: "create:block/nowhere", transform: sixteenth },
      ],
    };
    expect(rounded(blockShapes(withWheel, RESOURCES))).toEqual([
      { min: [0, 0.25, 0.25], max: [1, 0.75, 0.75] },
    ]);
  });

  it("builds a copycat's boxes from its kind, not from a model", () => {
    const slab: PaletteBlock = {
      ...block("copycats:copycat_slab", { type: "bottom", axis: "y" }),
      materials: { bottom: { name: "minecraft:stone", properties: {} } },
    };
    const boxes = rounded(blockShapes(slab, RESOURCES));
    expect(boxes.length).toBeGreaterThan(0);
    const top = Math.max(...boxes.map((box) => box.max[1]));
    const bottom = Math.min(...boxes.map((box) => box.min[1]));
    expect([bottom, top]).toEqual([0, 0.5]);
  });
});

import { describe, expect, it } from "vitest";
import {
  blockName,
  layerLabel,
  materialsOf,
  missingLine,
  sizeLine,
  type Schematic,
  type SchematicView,
} from "./schematics";

const SCHEMATIC: Schematic = {
  file: "heli.nbt",
  name: "heli",
  bytes: 7106,
  modifiedAt: 0,
  size: [29, 16, 33],
  blocks: 438,
  damaged: false,
};

const VIEW: SchematicView = {
  size: [3, 1, 1],
  palette: [
    {
      name: "create:shaft",
      properties: { axis: "y" },
      materials: {},
      parts: [],
      swappedTextures: {},
    },
    {
      name: "minecraft:stone",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
    },
    {
      name: "create:shaft",
      properties: { axis: "x" },
      materials: {},
      parts: [],
      swappedTextures: {},
    },
    {
      name: "copycats:copycat_layer",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
    },
  ],
  blocks: [0, 0, 0, 0, 1, 0, 0, 2, 2, 0, 0, 1, 2, 0, 0, 3],
  blockstates: {},
  models: {},
  atlas: "",
  textures: {},
  opaque: [],
  translucent: [],
  missing: [],
  names: { "create:shaft": "Shaft" },
  icons: { "create:shaft": "create:block/axis" },
  meshes: {},
  meshData: null,
};

describe("blockName", () => {
  it("takes the mod's name and makes one from the ID without it", () => {
    expect(blockName("create:shaft", { "create:shaft": "Shaft" })).toBe(
      "Shaft",
    );
    expect(blockName("copycats:copycat_half_layer", {})).toBe(
      "Copycat Half Layer",
    );
    expect(blockName("amendments:chipped/wall_wrought_iron_lantern", {})).toBe(
      "Wall Wrought Iron Lantern",
    );
  });
});

describe("materialsOf", () => {
  it("counts every state of a block as one material, most first", () => {
    expect(materialsOf(VIEW)).toEqual([
      {
        id: "create:shaft",
        name: "Shaft",
        count: 2,
        icon: "create:block/axis",
      },
      {
        id: "copycats:copycat_layer",
        name: "Copycat Layer",
        count: 1,
        icon: null,
      },
      { id: "minecraft:stone", name: "Stone", count: 1, icon: null },
    ]);
  });
});

describe("sizeLine", () => {
  it("names the size and the blocks, and nothing for a damaged file", () => {
    expect(sizeLine(SCHEMATIC)).toBe("29 x 16 x 33 · 438 blocks");
    expect(sizeLine({ ...SCHEMATIC, blocks: 28396 })).toBe(
      "29 x 16 x 33 · 28,396 blocks",
    );
    expect(sizeLine({ ...SCHEMATIC, blocks: 1 })).toBe(
      "29 x 16 x 33 · 1 block",
    );
    expect(sizeLine({ ...SCHEMATIC, size: null, blocks: null })).toBeNull();
  });
});

describe("missingLine", () => {
  it("names the blocks that are not drawn", () => {
    expect(missingLine([], {})).toBeNull();
    expect(missingLine(["create_submarine:submarine_propeller"], {})).toBe(
      "1 block is drawn by its mod in the game and is not shown here: Submarine Propeller",
    );
    expect(missingLine(["a:one", "b:two"], { "b:two": "Second" })).toBe(
      "2 blocks are drawn by their mods in the game and are not shown here: One, Second",
    );
  });
});

describe("layerLabel", () => {
  it("says all layers at the top and the range below it", () => {
    expect(layerLabel(16, 16)).toBe("All 16");
    expect(layerLabel(7, 16)).toBe("1 to 7");
  });
});

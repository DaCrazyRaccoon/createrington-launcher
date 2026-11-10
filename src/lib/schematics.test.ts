import { describe, expect, it } from "vitest";
import {
  AIR,
  blockName,
  familyMembers,
  familyOf,
  familyWord,
  fileNameProblem,
  materialsOf,
  missingLine,
  modifiedLabel,
  movingMaterialsOf,
  placedBlocksOf,
  rowOf,
  sameKind,
  sizeLine,
  suggestedName,
  unlistedBlocksOf,
  type Schematic,
  type SchematicBlock,
  type SchematicView,
} from "./schematics";

const CATALOG: SchematicBlock[] = [
  "chipped:boxed_spruce_planks",
  "minecraft:oak_planks",
  "minecraft:spruce_planks",
  "minecraft:dark_oak_planks",
  "minecraft:oak_log",
  "minecraft:spruce_log",
  "minecraft:dark_oak_log",
  "minecraft:oak_slab",
  "minecraft:spruce_slab",
  "minecraft:stripped_oak_log",
  "minecraft:stripped_spruce_log",
  "minecraft:stone",
  "minecraft:cobblestone",
  "biomesoplenty:fir_planks",
].map((id) => ({ id, name: null, modName: "Minecraft" }));
const KNOWN = new Set(CATALOG.map((block) => block.id));

describe("block swaps", () => {
  it("offers the same block in other materials first", () => {
    expect(
      sameKind(CATALOG, "minecraft:oak_planks").map((block) => block.id),
    ).toEqual([
      "minecraft:spruce_planks",
      "minecraft:dark_oak_planks",
      "biomesoplenty:fir_planks",
      "chipped:boxed_spruce_planks",
    ]);
    expect(sameKind(CATALOG, "minecraft:stone")).toEqual([]);
  });

  it("swaps the blocks of the same material that have a twin in the new one", () => {
    const used = [
      "minecraft:oak_planks",
      "minecraft:oak_log",
      "minecraft:oak_slab",
      "minecraft:stripped_oak_log",
      "minecraft:oak_fence",
      "minecraft:stone",
      "create:oak_window",
    ];
    expect(
      familyOf("minecraft:oak_planks", "minecraft:spruce_planks", used, KNOWN),
    ).toEqual({
      "minecraft:oak_log": "minecraft:spruce_log",
      "minecraft:oak_slab": "minecraft:spruce_slab",
      "minecraft:stripped_oak_log": "minecraft:stripped_spruce_log",
    });
    expect(
      familyOf(
        "minecraft:oak_planks",
        "minecraft:dark_oak_planks",
        used,
        KNOWN,
      ),
    ).toEqual({ "minecraft:oak_log": "minecraft:dark_oak_log" });
    expect(
      familyOf("minecraft:stone", "minecraft:cobblestone", used, KNOWN),
    ).toEqual({});
    expect(
      familyOf(
        "minecraft:stripped_oak_log",
        "minecraft:stripped_spruce_log",
        used,
        KNOWN,
      ),
    ).toEqual({});
    expect(familyOf("minecraft:oak_planks", AIR, used, KNOWN)).toEqual({});
    expect(familyWord("minecraft:dark_oak_log")).toBe("dark oak");
    expect(familyWord("minecraft:stripped_oak_log")).toBe("stripped oak");
    expect(familyMembers("minecraft:oak_planks", used)).toEqual([
      "minecraft:oak_log",
      "minecraft:oak_slab",
      "minecraft:stripped_oak_log",
      "minecraft:oak_fence",
    ]);
    expect(familyMembers("minecraft:stone", used)).toEqual([]);
  });

  it("suggests a name after the material swapped to", () => {
    expect(
      suggestedName("ship", {
        "minecraft:oak_planks": "minecraft:spruce_planks",
        "minecraft:oak_log": "minecraft:spruce_log",
      }),
    ).toBe("ship (spruce)");
    expect(
      suggestedName("ship", {
        "minecraft:oak_planks": "minecraft:spruce_planks",
        "minecraft:stone": "minecraft:cobblestone",
      }),
    ).toBe("ship (modified)");
    expect(
      suggestedName("ship", {
        "minecraft:stripped_oak_log": "minecraft:stripped_spruce_log",
      }),
    ).toBe("ship (spruce)");
    expect(
      suggestedName("ship", { "minecraft:stone": "minecraft:cobblestone" }),
    ).toBe("ship (modified)");
    expect(suggestedName("ship", { "minecraft:kelp": AIR })).toBe(
      "ship (modified)",
    );
    expect(modifiedLabel({ a: "b" })).toBe("1 block modified");
    expect(modifiedLabel({ a: "b", c: "d" })).toBe("2 blocks modified");
  });

  it("refuses a name the folder cannot hold", () => {
    expect(fileNameProblem("ship (spruce)")).toBeNull();
    expect(fileNameProblem("  ")).not.toBeNull();
    expect(fileNameProblem("a/b")).not.toBeNull();
    expect(fileNameProblem(".hidden")).not.toBeNull();
    expect(fileNameProblem("NUL")).not.toBeNull();
    expect(fileNameProblem("com1.backup")).not.toBeNull();
    expect(fileNameProblem("console")).toBeNull();
  });
});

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
      listedAs: "create:shaft",
    },
    {
      name: "minecraft:water",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
      listedAs: null,
    },
    {
      name: "create:shaft",
      properties: { axis: "x" },
      materials: {},
      parts: [],
      swappedTextures: {},
      listedAs: "create:shaft",
    },
    {
      name: "copycats:copycat_layer",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
      listedAs: "copycats:copycat_layer",
    },
    {
      name: "create:andesite_encased_shaft",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
      listedAs: "create:shaft",
    },
    {
      name: "minecraft:air",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
      listedAs: null,
    },
  ],
  blocks: [0, 0, 0, 0, 1, 0, 0, 2, 2, 0, 0, 1, 2, 0, 0, 3, 1, 0, 0, 4],
  blockstates: {},
  models: {},
  atlas: "",
  textures: {},
  opaque: [],
  translucent: [],
  missing: [],
  subLevels: [],
  items: [
    { id: "copycats:copycat_layer", count: 3 },
    { id: "create:shaft", count: 3 },
    { id: "minecraft:oak_planks", count: 1 },
  ],
  subLevelItems: [],
  names: { "create:shaft": "Shaft" },
  icons: { "create:shaft": "create:block/axis" },
  meshes: {},
  meshData: null,
};

const TURRET_STATE = {
  properties: {},
  materials: {},
  parts: [],
  swappedTextures: {},
};

const MOVING: SchematicView = {
  ...VIEW,
  palette: [
    ...VIEW.palette,
    { ...TURRET_STATE, name: "create:cogwheel", listedAs: "create:cogwheel" },
    { ...TURRET_STATE, name: "minecraft:water", listedAs: null },
    { ...TURRET_STATE, name: "create:shaft", listedAs: "create:shaft" },
  ],
  subLevels: [
    {
      size: [2, 1, 1],
      blocks: [0, 0, 0, 6, 1, 0, 0, 8],
      position: [0, 4, 0],
      orientation: [0, 0, 0, 1],
    },
    {
      size: [1, 2, 1],
      blocks: [0, 0, 0, 7, 0, 1, 0, 8],
      position: [1, 4, 0],
      orientation: [0, 0, 0, 1],
    },
  ],
  subLevelItems: [
    { id: "create:cogwheel", count: 1 },
    { id: "create:shaft", count: 2 },
  ],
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
  it("lists the items the game asks for, most first, each with the blocks it stands for", () => {
    expect(materialsOf(VIEW)).toEqual([
      {
        id: "copycats:copycat_layer",
        name: "Copycat Layer",
        count: 3,
        icon: null,
        blocks: ["copycats:copycat_layer"],
      },
      {
        id: "create:shaft",
        name: "Shaft",
        count: 3,
        icon: "create:block/axis",
        blocks: ["create:shaft", "create:andesite_encased_shaft"],
      },
      {
        id: "minecraft:oak_planks",
        name: "Oak Planks",
        count: 1,
        icon: null,
        blocks: [],
      },
    ]);
    expect(VIEW.palette.map(rowOf)).toEqual([
      "create:shaft",
      "minecraft:water",
      "create:shaft",
      "copycats:copycat_layer",
      "create:shaft",
      "minecraft:air",
    ]);
  });
});

describe("movingMaterialsOf", () => {
  it("lists what the sub-levels take apart from the rest, each with their own blocks", () => {
    expect(movingMaterialsOf(VIEW)).toEqual([]);
    expect(movingMaterialsOf(MOVING)).toEqual([
      {
        id: "create:shaft",
        name: "Shaft",
        count: 2,
        icon: "create:block/axis",
        blocks: ["create:shaft"],
      },
      {
        id: "create:cogwheel",
        name: "Cogwheel",
        count: 1,
        icon: null,
        blocks: ["create:cogwheel"],
      },
    ]);
    expect(materialsOf(MOVING)).toEqual(materialsOf(VIEW));
  });
});

describe("unlistedBlocksOf", () => {
  it("lists the placed blocks that take no item, by their block count", () => {
    const water = {
      id: "minecraft:water",
      name: "Water",
      icon: null,
      blocks: ["minecraft:water"],
    };
    expect(unlistedBlocksOf(VIEW)).toEqual([{ ...water, count: 1 }]);
    expect(unlistedBlocksOf(MOVING)).toEqual([{ ...water, count: 2 }]);
  });
});

describe("placedBlocksOf", () => {
  it("counts the blocks of every state of a block as one", () => {
    expect(placedBlocksOf(VIEW)).toEqual([
      { id: "create:shaft", name: "Shaft", count: 2 },
      { id: "minecraft:water", name: "Water", count: 1 },
      { id: "copycats:copycat_layer", name: "Copycat Layer", count: 1 },
      {
        id: "create:andesite_encased_shaft",
        name: "Andesite Encased Shaft",
        count: 1,
      },
    ]);
  });

  it("counts the blocks of the sub-levels with the rest", () => {
    const counts = Object.fromEntries(
      placedBlocksOf(MOVING).map(({ id, count }) => [id, count]),
    );
    expect(counts).toEqual({
      "create:shaft": 4,
      "minecraft:water": 2,
      "copycats:copycat_layer": 1,
      "create:andesite_encased_shaft": 1,
      "create:cogwheel": 1,
    });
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

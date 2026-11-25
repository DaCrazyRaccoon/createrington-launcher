import { describe, expect, it } from "vitest";
import type { PaletteBlock } from "../generated/PaletteBlock";
import type { SubLevel } from "../schematics";
import { appearTimes, BUILT } from "./animation";
import type { Ray } from "./camera";
import {
  animatedBlocks,
  arrangeBy,
  CHUNK,
  gridsOf,
  isStandingAt,
  layOut,
  listingOf,
  paletteLook,
  pickedBlock,
  solidsOf,
  type BoxesOf,
  type PaletteLook,
} from "./grids";
import type { Box, Vec3 } from "./vectors";

function block(
  name: string,
  properties: Record<string, string> = {},
  listedAs: string | null = name,
): PaletteBlock {
  return {
    name,
    properties,
    materials: {},
    listedAs,
    parts: [],
    swappedTextures: {},
    shift: null,
    partsOnly: false,
  };
}

const STONE = 0;
const GLASS = 1;
const SLAB = 2;
const PALETTE = [
  block("minecraft:stone"),
  block("minecraft:glass"),
  block("minecraft:oak_slab", { type: "bottom" }),
];
const LOOK = paletteLook({
  palette: PALETTE,
  opaque: ["minecraft:stone"],
  translucent: ["minecraft:glass"],
});
const WHOLE: Box = { min: [0, 0, 0], max: [1, 1, 1] };
const HALF: Box = { min: [0, 0, 0], max: [1, 0.5, 1] };
const boxesOf: BoxesOf = (palette) => (palette === SLAB ? [HALF] : [WHOLE]);

const TURRET: SubLevel = {
  size: [2, 1, 1],
  blocks: [0, 0, 0, GLASS, 1, 0, 0, STONE],
  position: [3, 2, 1],
  orientation: [0, Math.SQRT1_2, 0, Math.SQRT1_2],
};

function down(x: number, z: number, from = 20): Ray {
  return { origin: [x, from, z], direction: [0, -1, 0] };
}

describe("paletteLook", () => {
  const look = paletteLook({
    palette: [
      block("minecraft:stone"),
      block("minecraft:water", { level: "0" }),
      block("minecraft:lava", { level: "0" }),
      block("minecraft:oak_slab", { type: "bottom", waterlogged: "true" }),
      block("minecraft:oak_slab", { type: "bottom", waterlogged: "false" }),
    ],
    opaque: ["minecraft:stone"],
    translucent: [],
  });

  it("keeps a state per palette entry with its properties", () => {
    expect(look.states.map((state) => state.getName().toString())).toEqual([
      "minecraft:stone",
      "minecraft:water",
      "minecraft:lava",
      "minecraft:oak_slab",
      "minecraft:oak_slab",
    ]);
    expect(look.states[3].getProperty("type")).toBe("bottom");
  });

  it("hides the faces behind an opaque block only", () => {
    expect(look.hides).toEqual([true, false, false, false, false]);
  });

  it("counts water and a waterlogged block as wet, lava and dry blocks not", () => {
    expect(look.wet).toEqual([false, true, false, true, false]);
  });

  it("counts only a waterlogged block that is not water itself as soaked", () => {
    expect(look.soaked).toEqual([false, false, false, true, false]);
  });

  it("draws a copycat and a block made of parts under a name of their own", () => {
    const copycat: PaletteBlock = {
      ...block("copycats:copycat_slab"),
      materials: { bottom: { name: "minecraft:glass", properties: {} } },
    };
    const partsOnly: PaletteBlock = {
      ...block("create:girder"),
      parts: [{ model: "create:block/girder/pole", transform: [] }],
      partsOnly: true,
    };
    const drawn = paletteLook({
      palette: [copycat, partsOnly, block("minecraft:stone")],
      opaque: [],
      translucent: ["minecraft:glass"],
    });
    expect(drawn.states.map((state) => state.getName().toString())).toEqual([
      "copycats:copycat_slab/translucent",
      "create:girder/parts",
      "minecraft:stone",
    ]);
    expect(drawn.tags[0]).toBeDefined();
    expect(drawn.tags[1]).toBeDefined();
    expect(drawn.tags[2]).toBeUndefined();
  });
});

describe("listingOf", () => {
  it("lists each block under its item and numbers the items once", () => {
    const listing = listingOf([
      block("minecraft:stone"),
      block("minecraft:oak_slab", { type: "top" }),
      block("minecraft:oak_slab", { type: "bottom" }),
      block("create:belt", {}, "create:belt_connector"),
      block("minecraft:piston_head", {}, null),
    ]);
    expect(listing.materials).toEqual([
      "minecraft:stone",
      "minecraft:oak_slab",
      "create:belt_connector",
      "minecraft:piston_head",
    ]);
    expect(listing.materialOf).toEqual([0, 1, 1, 2, 3]);
    expect(listing.listed[3]).toBe("create:belt_connector");
  });
});

describe("layOut", () => {
  const blocks = [0, 0, 0, STONE, 1, 2, 3, GLASS, 9, 0, 0, SLAB];
  const grid = layOut(0, [10, 3, 4], blocks, null, LOOK);

  it("keeps each block under the key of its cell, in the order they came", () => {
    expect(grid.blocks.map((placed) => placed.pos)).toEqual([
      [0, 0, 0],
      [1, 2, 3],
      [9, 0, 0],
    ]);
    expect(grid.cells).toEqual([0, grid.keyOf(1, 2, 3), grid.keyOf(9, 0, 0)]);
    expect(grid.byKey.get(grid.keyOf(1, 2, 3))?.palette).toBe(GLASS);
    expect(new Set(grid.cells).size).toBe(3);
  });

  it("answers what is at a cell and nothing outside the box", () => {
    expect(grid.paletteAt(1, 2, 3)).toBe(GLASS);
    expect(grid.paletteAt(1, 2, 2)).toBe(-1);
    expect(grid.paletteAt(-1, 0, 0)).toBe(-1);
    expect(grid.paletteAt(10, 0, 0)).toBe(-1);
    expect(grid.opaqueAt(0, 0, 0)).toBe(true);
    expect(grid.opaqueAt(1, 2, 3)).toBe(false);
    expect(grid.opaqueAt(0, 3, 0)).toBe(false);
  });

  it("answers for the renderer as a structure", () => {
    expect(grid.structure.getSize()).toEqual([10, 3, 4]);
    expect(grid.structure.getBlock([9, 0, 0])?.state).toBe(LOOK.states[SLAB]);
    expect(grid.structure.getBlock([5, 0, 0])).toBeNull();
    expect(grid.structure.getBlock([0, -1, 0])).toBeNull();
  });

  it("gathers the blocks into chunks of eight, numbered as they appear", () => {
    expect(CHUNK).toBe(8);
    expect(grid.chunks.map((chunk) => [...chunk.pos])).toEqual([
      [0, 0, 0],
      [1, 0, 0],
    ]);
    expect(grid.chunks.map((chunk) => chunk.slot)).toEqual([0, 1]);
    expect(grid.chunks[0].blocks).toHaveLength(2);
    expect(grid.chunks[1].blocks[0].palette).toBe(SLAB);
  });

  it("tells wet from soaked", () => {
    const look: PaletteLook = {
      ...LOOK,
      wet: [false, true, true],
      soaked: [false, false, true],
    };
    const wet = layOut(0, [10, 3, 4], blocks, null, look);
    expect(wet.wetAt(0, 0, 0)).toBe(false);
    expect(wet.wetAt(1, 2, 3)).toBe(true);
    expect(wet.soakedAt(1, 2, 3)).toBe(false);
    expect(wet.soakedAt(9, 0, 0)).toBe(true);
    expect(wet.wetAt(9, 0, 0)).toBe(true);
    expect(wet.wetAt(10, 0, 0)).toBe(false);
  });
});

describe("gridsOf", () => {
  const grids = gridsOf(
    { size: [4, 4, 4], blocks: [0, 0, 0, STONE], subLevels: [TURRET] },
    LOOK,
  );

  it("lays out the structure first, then each part that moves on its own", () => {
    expect(grids.map((grid) => grid.index)).toEqual([0, 1]);
    expect(grids[0].placement).toBeNull();
    expect(grids[0].inverse).toBeNull();
    expect(grids[1].size).toEqual([2, 1, 1]);
    expect(grids[1].placement).not.toBeNull();
    expect(grids[1].inverse).not.toBeNull();
    expect(grids[1].chunks.every((chunk) => chunk.grid === 1)).toBe(true);
  });

  it("puts a moving part's blocks where they stand in the structure", () => {
    const animated = animatedBlocks(grids, [7, 8, 9]);
    expect(animated).toEqual([
      { x: 0, y: 0, z: 0, material: 7 },
      { x: 3, y: 2, z: 0, material: 8 },
      { x: 3, y: 2, z: -1, material: 7 },
    ]);
  });
});

describe("arrangeBy", () => {
  it("gives each grid its own blocks' times, by cell", () => {
    const grids = gridsOf(
      {
        size: [2, 2, 2],
        blocks: [1, 1, 1, STONE, 0, 0, 0, STONE],
        subLevels: [TURRET],
      },
      LOOK,
    );
    arrangeBy(grids, new Float32Array([0.5, 0.25, 0.75, 1]));
    const [main, part] = grids;
    expect(main.appear).toHaveLength(8);
    expect(main.appear?.[main.keyOf(1, 1, 1)]).toBe(0.5);
    expect(main.appear?.[main.keyOf(0, 0, 0)]).toBe(0.25);
    expect(main.appear?.[main.keyOf(0, 1, 0)]).toBe(0);
    expect(part.appear).toHaveLength(2);
    expect(part.appear?.[part.keyOf(0, 0, 0)]).toBe(0.75);
    expect(part.appear?.[part.keyOf(1, 0, 0)]).toBe(1);
  });
});

describe("isStandingAt", () => {
  const grid = layOut(
    0,
    [2, 1, 1],
    [0, 0, 0, STONE, 1, 0, 0, STONE],
    null,
    LOOK,
  );

  it("counts every block as standing before any order was chosen", () => {
    expect(isStandingAt(grid, 0, 0)).toBe(true);
  });

  it("counts a block as standing once the build has passed its time", () => {
    arrangeBy([grid], new Float32Array([0.2, 0.6]));
    expect(isStandingAt(grid, 0, 0.5)).toBe(true);
    expect(isStandingAt(grid, 1, 0.5)).toBe(false);
    expect(isStandingAt(grid, 1, BUILT)).toBe(true);
  });
});

describe("solidsOf", () => {
  const blocks = [1, 0, 1, STONE, 1, 1, 1, SLAB, 6, 0, 6, STONE];
  const size: Vec3 = [8, 4, 8];

  function standing(build = BUILT) {
    const grid = layOut(0, size, blocks, null, LOOK);
    return { grid, solids: solidsOf(grid, boxesOf, () => build) };
  }

  it("gives the boxes of the blocks around a body, moved to their cells", () => {
    const { solids } = standing();
    const found = solids([1.2, 0.5, 1.2], [1.8, 2.3, 1.8]);
    expect(found).toEqual([
      { min: [1, 0, 1], max: [2, 1, 2] },
      { min: [1, 1, 1], max: [2, 1.5, 2] },
    ]);
  });

  it("leaves out what is out of reach", () => {
    const { solids } = standing();
    expect(solids([3.5, 0.5, 3.5], [4, 2, 4])).toEqual([]);
  });

  it("lays a floor under the build for a body that reaches below it", () => {
    const { solids } = standing();
    const found = solids([20, -0.5, 20], [21, 1.5, 21]);
    expect(found).toHaveLength(1);
    expect(found[0].max[1]).toBe(0);
    expect(found[0].min[0]).toBeLessThan(-1000);
    expect(found[0].max[2]).toBeGreaterThan(1000);
  });

  it("leaves out a block the build has not reached", () => {
    const { grid } = standing();
    let build = 0.5;
    const solids = solidsOf(grid, boxesOf, () => build);
    arrangeBy(
      [grid],
      appearTimes("layers", animatedBlocks([grid], [0, 1, 2]), size),
    );
    const low: Vec3 = [1.2, 0.5, 1.2];
    const high: Vec3 = [1.8, 2.3, 1.8];
    expect(solids(low, high)).toEqual([{ min: [1, 0, 1], max: [2, 1, 2] }]);
    build = BUILT;
    expect(solids(low, high)).toHaveLength(2);
    build = 0;
    expect(solids(low, high)).toEqual([]);
  });
});

describe("pickedBlock", () => {
  const view = {
    size: [4, 4, 4] as Vec3,
    blocks: [0, 0, 0, STONE, 0, 1, 0, SLAB, 2, 0, 2, GLASS],
    subLevels: [TURRET],
  };

  it("picks the first block along the ray", () => {
    const grids = gridsOf(view, LOOK);
    expect(pickedBlock(grids, down(0.5, 0.5), boxesOf, BUILT)).toEqual({
      pos: [0, 1, 0],
      palette: SLAB,
    });
    expect(pickedBlock(grids, down(2.5, 2.5), boxesOf, BUILT)).toEqual({
      pos: [2, 0, 2],
      palette: GLASS,
    });
  });

  it("picks nothing where the ray meets no block", () => {
    const grids = gridsOf(view, LOOK);
    expect(pickedBlock(grids, down(1.5, 1.5), boxesOf, BUILT)).toBeNull();
    expect(pickedBlock(grids, down(40, 40), boxesOf, BUILT)).toBeNull();
  });

  it("passes the empty half above a slab and hits what stands behind", () => {
    const grids = gridsOf(view, LOOK);
    const across: Ray = { origin: [-5, 1.75, 0.5], direction: [1, 0, 0] };
    expect(pickedBlock(grids, across, boxesOf, BUILT)).toBeNull();
    const lower: Ray = { origin: [-5, 1.25, 0.5], direction: [1, 0, 0] };
    expect(pickedBlock(grids, lower, boxesOf, BUILT)?.palette).toBe(SLAB);
  });

  it("picks a block that has no shape of its own as a whole block", () => {
    const grids = gridsOf(view, LOOK);
    const shapeless: BoxesOf = () => [];
    expect(pickedBlock(grids, down(2.5, 2.5), shapeless, BUILT)?.palette).toBe(
      GLASS,
    );
  });

  it("looks through a block the build has not reached", () => {
    const grids = gridsOf(view, LOOK);
    const blocks = animatedBlocks(grids, [0, 1, 2]);
    arrangeBy(grids, appearTimes("layers", blocks, view.size));
    const slabAt = grids[0].appear?.[grids[0].keyOf(0, 1, 0)] ?? 0;
    expect(slabAt).toBeGreaterThan(0);
    expect(pickedBlock(grids, down(0.5, 0.5), boxesOf, slabAt)).toEqual({
      pos: [0, 0, 0],
      palette: STONE,
    });
  });

  it("picks a block of a moving part where it stands in the structure", () => {
    const grids = gridsOf(view, LOOK);
    expect(pickedBlock(grids, down(3.5, 0.5), boxesOf, BUILT)).toEqual({
      pos: [3, 2, 0],
      palette: GLASS,
    });
    expect(pickedBlock(grids, down(3.5, -0.5), boxesOf, BUILT)).toEqual({
      pos: [3, 2, -1],
      palette: STONE,
    });
  });

  it("picks the nearer of the structure and a moving part", () => {
    const under = { ...view, blocks: [3, 0, 0, STONE] };
    const grids = gridsOf(under, LOOK);
    expect(pickedBlock(grids, down(3.5, 0.5), boxesOf, BUILT)?.palette).toBe(
      GLASS,
    );
    const up: Ray = { origin: [3.5, -5, 0.5], direction: [0, 1, 0] };
    expect(pickedBlock(grids, up, boxesOf, BUILT)).toEqual({
      pos: [3, 0, 0],
      palette: STONE,
    });
  });
});

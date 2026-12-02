import { mat4, type vec3 } from "gl-matrix";
import {
  BlockState,
  Identifier,
  type BlockPos,
  type StructureProvider,
} from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import { rowOf, type SchematicView } from "../schematics";
import { isStanding, type AnimatedBlock } from "./animation";
import { castRay, type Ray } from "./camera";
import { copycatStateName, copycatTag } from "./copycats";
import type { MeshedBlock, OpaqueAt } from "./lighting";
import { drawnName, partsTag } from "./parts";
import { cellAround, placementOf, rayInto } from "./sub-levels";
import { WHOLE_BLOCK, type Box, type Vec3 } from "./vectors";
import type { Solids } from "./walking";

export interface Chunk {
  pos: vec3;
  blocks: MeshedBlock[];
  grid: number;
  slot: number;
}

export interface PaletteLook {
  states: BlockState[];
  tags: (NbtCompound | undefined)[];
  hides: boolean[];
  wet: boolean[];
  soaked: boolean[];
}

export interface Listing {
  materials: string[];
  listed: string[];
  materialOf: number[];
}

export interface Grid {
  index: number;
  size: Vec3;
  placement: mat4 | null;
  inverse: mat4 | null;
  byKey: Map<number, MeshedBlock>;
  chunks: Chunk[];
  blocks: MeshedBlock[];
  cells: number[];
  appear: Float32Array | null;
  keyOf: (x: number, y: number, z: number) => number;
  paletteAt: (x: number, y: number, z: number) => number;
  opaqueAt: OpaqueAt;
  wetAt: OpaqueAt;
  soakedAt: OpaqueAt;
  structure: StructureProvider;
}

export interface PickedBlock {
  pos: Vec3;
  palette: number;
}

export type BoxesOf = (palette: number) => Box[];

type Palette = Pick<SchematicView, "palette" | "opaque" | "translucent">;
type Placing = Pick<SchematicView, "size" | "blocks" | "subLevels">;

export const CHUNK = 8;
const EMPTY = -1;
const DRY = 0;
const WET = 1;
const SOAKED = 2;
const FLOOR_REACH = 1_000_000;
const FLOOR: Box = {
  min: [-FLOOR_REACH, -1, -FLOOR_REACH],
  max: [FLOOR_REACH, 0, FLOOR_REACH],
};
const PICK_REACH = 1000;

export function paletteLook(view: Palette): PaletteLook {
  const translucent = new Set(view.translucent);
  const opaque = new Set(view.opaque);
  const named = view.palette.map(
    (block) => new BlockState(Identifier.parse(block.name), {}),
  );
  const soaked = view.palette.map(
    (block, index) =>
      block.properties.waterlogged === "true" && !named[index].isWaterlogged(),
  );
  return {
    states: view.palette.map(
      (block) =>
        new BlockState(
          Identifier.parse(
            drawnName(block, copycatStateName(block, translucent)),
          ),
          block.properties,
        ),
    ),
    tags: view.palette.map((block) => copycatTag(block) ?? partsTag(block)),
    hides: view.palette.map((block) => opaque.has(block.name)),
    wet: named.map(
      (state, index) =>
        soaked[index] || (state.isWaterlogged() && !state.is("lava")),
    ),
    soaked,
  };
}

export function listingOf(palette: SchematicView["palette"]): Listing {
  const listed = palette.map(rowOf);
  const materials = [...new Set(listed)];
  return {
    materials,
    listed,
    materialOf: listed.map((material) => materials.indexOf(material)),
  };
}

export function layOut(
  index: number,
  size: Vec3,
  blocks: number[],
  placement: mat4 | null,
  look: PaletteLook,
): Grid {
  const [width, height, length] = size;
  const keyOf = (x: number, y: number, z: number) =>
    (x * height + y) * length + z;
  const inside = (x: number, y: number, z: number) =>
    x >= 0 && y >= 0 && z >= 0 && x < width && y < height && z < length;
  const rows = Math.ceil(height / CHUNK);
  const lanes = Math.ceil(length / CHUNK);
  const chunkKeyOf = (x: number, y: number, z: number) =>
    (x * rows + y) * lanes + z;
  const byKey = new Map<number, MeshedBlock>();
  const chunkMap = new Map<number, Chunk>();
  const opaqueGrid = new Uint8Array(width * height * length);
  const wetGrid = new Uint8Array(width * height * length);
  const paletteGrid = new Int32Array(width * height * length).fill(EMPTY);
  const cells: number[] = [];
  const all: MeshedBlock[] = [];
  for (let at = 0; at + 3 < blocks.length; at += 4) {
    const [x, y, z, state] = blocks.slice(at, at + 4);
    const key = keyOf(x, y, z);
    const placed: MeshedBlock = {
      pos: [x, y, z],
      state: look.states[state],
      palette: state,
      nbt: look.tags[state],
    };
    cells.push(key);
    all.push(placed);
    byKey.set(key, placed);
    paletteGrid[key] = state;
    if (look.hides[state]) opaqueGrid[key] = 1;
    if (look.wet[state]) wetGrid[key] = look.soaked[state] ? SOAKED : WET;
    const pos: vec3 = [
      Math.floor(x / CHUNK),
      Math.floor(y / CHUNK),
      Math.floor(z / CHUNK),
    ];
    const chunkKey = chunkKeyOf(pos[0], pos[1], pos[2]);
    let chunk = chunkMap.get(chunkKey);
    if (!chunk) {
      chunk = { pos, blocks: [], grid: index, slot: chunkMap.size };
      chunkMap.set(chunkKey, chunk);
    }
    chunk.blocks.push(placed);
  }
  const grid: Grid = {
    index,
    size,
    placement,
    inverse: placement ? mat4.invert(mat4.create(), placement) : null,
    byKey,
    chunks: [...chunkMap.values()],
    blocks: all,
    cells,
    appear: null,
    keyOf,
    paletteAt: (x, y, z) =>
      inside(x, y, z) ? paletteGrid[keyOf(x, y, z)] : EMPTY,
    opaqueAt: (x, y, z) => inside(x, y, z) && opaqueGrid[keyOf(x, y, z)] === 1,
    wetAt: (x, y, z) => inside(x, y, z) && wetGrid[keyOf(x, y, z)] !== DRY,
    soakedAt: (x, y, z) =>
      inside(x, y, z) && wetGrid[keyOf(x, y, z)] === SOAKED,
    structure: {
      getSize: (): BlockPos => [width, height, length],
      getBlocks: () => [],
      getBlock: (pos: BlockPos) =>
        inside(...pos) ? (byKey.get(keyOf(...pos)) ?? null) : null,
    },
  };
  return grid;
}

export function gridsOf(view: Placing, look: PaletteLook): Grid[] {
  return [
    layOut(0, view.size, view.blocks, null, look),
    ...view.subLevels.map((part, at) =>
      layOut(at + 1, part.size, part.blocks, placementOf(part), look),
    ),
  ];
}

export function animatedBlocks(
  grids: Grid[],
  materialOf: number[],
): AnimatedBlock[] {
  return grids.flatMap((grid) =>
    grid.blocks.map(({ pos, palette }) => {
      const [x, y, z] = grid.placement ? cellAround(pos, grid.placement) : pos;
      return { x, y, z, material: materialOf[palette] };
    }),
  );
}

export function arrangeBy(grids: Grid[], times: Float32Array): void {
  let first = 0;
  for (const grid of grids) {
    const [across, up, along] = grid.size;
    const byCell = new Float32Array(across * up * along);
    grid.cells.forEach((cell, at) => {
      byCell[cell] = times[first + at];
    });
    first += grid.cells.length;
    grid.appear = byCell;
  }
}

export function isStandingAt(grid: Grid, key: number, build: number): boolean {
  return grid.appear === null || isStanding(grid.appear[key], build);
}

export function solidsOf(
  grid: Grid,
  boxesOf: BoxesOf,
  buildNow: () => number,
): Solids {
  const [width, height, length] = grid.size;
  return (low, high) => {
    const build = buildNow();
    const found: Box[] = [];
    if (low[1] < 0) found.push(FLOOR);
    const x0 = Math.max(0, Math.floor(low[0]) - 1);
    const y0 = Math.max(0, Math.floor(low[1]) - 1);
    const z0 = Math.max(0, Math.floor(low[2]) - 1);
    const x1 = Math.min(width - 1, Math.floor(high[0]) + 1);
    const y1 = Math.min(height - 1, Math.floor(high[1]) + 1);
    const z1 = Math.min(length - 1, Math.floor(high[2]) + 1);
    for (let x = x0; x <= x1; x++) {
      for (let y = y0; y <= y1; y++) {
        for (let z = z0; z <= z1; z++) {
          const key = grid.keyOf(x, y, z);
          const placed = grid.byKey.get(key);
          if (!placed || !isStandingAt(grid, key, build)) continue;
          for (const box of boxesOf(placed.palette)) {
            found.push({
              min: [box.min[0] + x, box.min[1] + y, box.min[2] + z],
              max: [box.max[0] + x, box.max[1] + y, box.max[2] + z],
            });
          }
        }
      }
    }
    return found;
  };
}

export function pickedBlock(
  grids: Grid[],
  ray: Ray,
  boxesOf: BoxesOf,
  build: number,
): PickedBlock | null {
  let nearest: { grid: Grid; key: number; distance: number } | null = null;
  for (const grid of grids) {
    const hit = castRay(
      grid.inverse ? rayInto(ray, grid.inverse) : ray,
      grid.size,
      PICK_REACH,
      (x, y, z) => {
        const key = grid.keyOf(x, y, z);
        const placed = grid.byKey.get(key);
        if (!placed || !isStandingAt(grid, key, build)) return [];
        const boxes = boxesOf(placed.palette);
        return boxes.length > 0 ? boxes : [WHOLE_BLOCK];
      },
    );
    if (hit && (nearest === null || hit.distance < nearest.distance)) {
      nearest = { grid, key: grid.keyOf(...hit.cell), distance: hit.distance };
    }
  }
  const placed = nearest?.grid.byKey.get(nearest.key);
  if (!nearest || !placed) return null;
  const { placement } = nearest.grid;
  return {
    pos: placement ? cellAround(placed.pos, placement) : placed.pos,
    palette: placed.palette,
  };
}

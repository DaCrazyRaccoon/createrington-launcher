import { mat4, type vec3 } from "gl-matrix";
import type { BlockPos, BlockState, StructureProvider } from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import type { OpaqueAt } from "./lighting";

export type Size = [number, number, number];

export interface Placed {
  pos: BlockPos;
  state: BlockState;
  palette: number;
  nbt?: NbtCompound;
}

export interface Chunk {
  pos: vec3;
  blocks: Placed[];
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

export interface Grid {
  index: number;
  size: Size;
  placement: mat4 | null;
  inverse: mat4 | null;
  byKey: Map<number, Placed>;
  chunks: Chunk[];
  blocks: Placed[];
  cells: number[];
  appear: Float32Array | null;
  keyOf: (x: number, y: number, z: number) => number;
  inside: (x: number, y: number, z: number) => boolean;
  paletteAt: (x: number, y: number, z: number) => number;
  opaqueAt: OpaqueAt;
  wetAt: OpaqueAt;
  soakedAt: OpaqueAt;
  structure: StructureProvider;
}

export const CHUNK = 8;
const EMPTY = -1;
const DRY = 0;
const WET = 1;
const SOAKED = 2;

export function layOut(
  index: number,
  size: Size,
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
  const byKey = new Map<number, Placed>();
  const chunkMap = new Map<number, Chunk>();
  const opaqueGrid = new Uint8Array(width * height * length);
  const wetGrid = new Uint8Array(width * height * length);
  const paletteGrid = new Int32Array(width * height * length).fill(EMPTY);
  const cells: number[] = [];
  const all: Placed[] = [];
  for (let at = 0; at + 3 < blocks.length; at += 4) {
    const [x, y, z, state] = blocks.slice(at, at + 4);
    const key = keyOf(x, y, z);
    const placed: Placed = {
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
    inside,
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

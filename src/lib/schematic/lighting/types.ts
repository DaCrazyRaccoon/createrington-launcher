import type { mat4 } from "gl-matrix";
import type { BlockPos } from "deepslate/core";
import type { Mesh } from "deepslate/render";

export type OpaqueAt = (x: number, y: number, z: number) => boolean;

/** The material index of the block at a position, -1 where there is none. */
export type MaterialAt = (x: number, y: number, z: number) => number;

export interface Extent {
  low: [number, number, number];
  high: [number, number, number];
}

export type BlockFinish = (mesh: Mesh, pos: BlockPos) => void;

export type WetAt = (x: number, y: number, z: number) => boolean;

export interface Water {
  /** Whether a position holds water: a water block, a block that always stands in water such as kelp, or a waterlogged block. */
  wetAt: WetAt;
  /** Whether a position holds a block made waterlogged by its `waterlogged` property, whose water is drawn here instead of by deepslate. */
  soakedAt: WetAt;
  /** The atlas rectangles of the water textures, which tell a block's water apart from the block. */
  tiles: [number, number, number, number][];
}

/** The index of a cell in the structure's grid, which the animation's appear times are kept by. */
export type CellOf = (x: number, y: number, z: number) => number;

export interface Lighting {
  extent: Extent;
  opaqueAt: OpaqueAt;
  materialAt: MaterialAt;
  retexture?: BlockFinish;
  water?: Water;
  cellOf?: CellOf;
  /** Whether a block keeps every face toward its neighbours, so that an animation that hides some of them leaves no holes. Such a build has no smooth lighting either, as the neighbours it would darken toward come and go. */
  loose?: () => boolean;
}

/** The animation's state in the renderer: blocks whose appear time is below `build` are drawn, each one growing over `span`; `explode` moves them apart. */
export interface Animated {
  build: number;
  span: number;
  explode: number;
}

export interface SunFrame {
  matrix: mat4;
  texel: number;
  depthRange: number;
}

export interface Daylight {
  sun: [number, number, number];
  sky: [number, number, number];
}

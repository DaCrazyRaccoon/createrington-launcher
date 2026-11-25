import type { mat4 } from "gl-matrix";
import type { BlockPos, BlockState } from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import type { Mesh } from "deepslate/render";
import type { Vec3 } from "../vectors";

export type OpaqueAt = (x: number, y: number, z: number) => boolean;

export interface MeshedBlock {
  pos: BlockPos;
  state: BlockState;
  palette: number;
  nbt?: NbtCompound;
}

export type PaletteFinish = (mesh: Mesh, palette: number) => void;

export type WetAt = (x: number, y: number, z: number) => boolean;

export interface Water {
  wetAt: WetAt;
  soakedAt: WetAt;
  tiles: [number, number, number, number][];
}

export type CellOf = (x: number, y: number, z: number) => number;

export interface PartLighting {
  opaqueAt: OpaqueAt;
  paletteAt: (x: number, y: number, z: number) => number;
  stateOf: (palette: number) => BlockState;
  materialOf: (palette: number) => number;
  adjust?: PaletteFinish;
  water?: Water;
  cellOf?: CellOf;
}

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
  sun: Vec3;
  sky: Vec3;
}

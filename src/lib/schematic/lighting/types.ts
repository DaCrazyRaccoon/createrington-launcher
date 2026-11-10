import type { mat4 } from "gl-matrix";
import type { BlockPos } from "deepslate/core";
import type { Mesh } from "deepslate/render";

export type OpaqueAt = (x: number, y: number, z: number) => boolean;

export type MaterialAt = (x: number, y: number, z: number) => number;

export interface Extent {
  low: [number, number, number];
  high: [number, number, number];
}

export type BlockFinish = (mesh: Mesh, pos: BlockPos) => void;

export type WetAt = (x: number, y: number, z: number) => boolean;

export interface Water {
  wetAt: WetAt;
  soakedAt: WetAt;
  tiles: [number, number, number, number][];
}

export type CellOf = (x: number, y: number, z: number) => number;

export interface Lighting {
  extent: Extent;
  opaqueAt: OpaqueAt;
  materialAt: MaterialAt;
  retexture?: BlockFinish;
  water?: Water;
  cellOf?: CellOf;
  keepsEveryFace?: () => boolean;
}

export type PartLighting = Omit<Lighting, "extent">;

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

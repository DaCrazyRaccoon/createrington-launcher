import { vec3, type mat4 } from "gl-matrix";

export type Vec3 = [number, number, number];

export interface Box {
  min: Vec3;
  max: Vec3;
}

export interface Bounds {
  low: Vec3;
  high: Vec3;
}

export const WHOLE_BLOCK: Box = { min: [0, 0, 0], max: [1, 1, 1] };

export function transformed(point: Vec3, by: mat4): Vec3 {
  const moved = vec3.transformMat4(vec3.create(), point, by);
  return [moved[0], moved[1], moved[2]];
}

export function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}

export function smoothstep(t: number): number {
  return t * t * (3 - 2 * t);
}

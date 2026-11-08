import { mat4, vec3 } from "gl-matrix";
import { clamp01 } from "./smooth";
import type { Daylight, Extent, SunFrame } from "./types";

const SUN_FROM: [number, number, number] = [-0.3, 0.9, 0.6];
export const SUN = vec3.normalize(vec3.create(), SUN_FROM) as [
  number,
  number,
  number,
];
const TEXELS_PER_BLOCK = 12;
const SMALLEST_SHADOW_MAP = 512;
const LARGEST_SHADOW_MAP = 4096;
const SHADOW_PAD = 1;

const FULL_DAY_ELEVATION = Math.PI * 0.36;
export const WHITE_DAY: Daylight = { sun: [1, 1, 1], sky: [1, 1, 1] };
const DAWN_SUN: [number, number, number] = [1, 0.42, 0.18];
const DAWN_SKY: [number, number, number] = [0.38, 0.43, 0.68];

/** The colour of the sunlight and of the sky's light for a sun direction: warm and dim when the sun stands low, white at noon. */
export function daylight(toward: [number, number, number]): Daylight {
  const t = clamp01(Math.asin(clamp01(toward[1])) / FULL_DAY_ELEVATION);
  const day = t * t * (3 - 2 * t);
  const mix = (low: [number, number, number]) =>
    low.map((part) => part + (1 - part) * day) as [number, number, number];
  return { sun: mix(DAWN_SUN), sky: mix(DAWN_SKY) };
}

/** The side of the square shadow map for an extent: about 12 texels per block, a power of two between 512 and the largest the GPU allows. */
export function shadowMapSize(extent: Extent, largest: number): number {
  const sides = [0, 1, 2].map((axis) => extent.high[axis] - extent.low[axis]);
  const wanted = Math.hypot(...sides) * TEXELS_PER_BLOCK;
  const power = 2 ** Math.ceil(Math.log2(Math.max(1, wanted)));
  return Math.max(
    SMALLEST_SHADOW_MAP,
    Math.min(LARGEST_SHADOW_MAP, largest, power),
  );
}

/** The sun's view and orthographic projection, fitted around the extent, and what one shadow texel spans in blocks. */
export function sunFrame(
  extent: Extent,
  size: number,
  toward: [number, number, number] = SUN,
): SunFrame {
  const center = vec3.fromValues(
    (extent.low[0] + extent.high[0]) / 2,
    (extent.low[1] + extent.high[1]) / 2,
    (extent.low[2] + extent.high[2]) / 2,
  );
  const sides = [0, 1, 2].map((axis) => extent.high[axis] - extent.low[axis]);
  const radius = Math.max(1, Math.hypot(...sides) / 2);
  const eye = vec3.scaleAndAdd(vec3.create(), center, toward, radius * 2 + 1);
  const view = mat4.lookAt(mat4.create(), eye, center, [0, 1, 0]);
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (const x of [extent.low[0], extent.high[0]]) {
    for (const y of [extent.low[1], extent.high[1]]) {
      for (const z of [extent.low[2], extent.high[2]]) {
        const seen = vec3.transformMat4(vec3.create(), [x, y, z], view);
        for (let axis = 0; axis < 3; axis++) {
          low[axis] = Math.min(low[axis], seen[axis]);
          high[axis] = Math.max(high[axis], seen[axis]);
        }
      }
    }
  }
  const near = -high[2] - SHADOW_PAD;
  const far = -low[2] + SHADOW_PAD;
  const projection = mat4.ortho(
    mat4.create(),
    low[0] - SHADOW_PAD,
    high[0] + SHADOW_PAD,
    low[1] - SHADOW_PAD,
    high[1] + SHADOW_PAD,
    near,
    far,
  );
  const span = Math.max(high[0] - low[0], high[1] - low[1]) + 2 * SHADOW_PAD;
  return {
    matrix: mat4.multiply(mat4.create(), projection, view),
    texel: span / size,
    depthRange: far - near,
  };
}

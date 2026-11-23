import type { BlockPos } from "deepslate/core";
import type { Mesh } from "deepslate/render";
import { clamp01, type Vec3 } from "../vectors";
import type { OpaqueAt } from "./types";

const OPEN = 1;
const BLOCKED = 0.2;
const FLUSH = 1e-3;
const AXIS = 0.99;
const NOT_ALIGNED = -1;

export type Shades = [number, number, number, number];

export function alignedAxis(x: number, y: number, z: number): number {
  if (Math.abs(x) > AXIS) return 0;
  if (Math.abs(y) > AXIS) return 1;
  if (Math.abs(z) > AXIS) return 2;
  return NOT_ALIGNED;
}

export function isFlush(coordinate: number, boundary: number): boolean {
  return Math.abs(coordinate - boundary) < FLUSH;
}

export function cornerShades(
  out: Shades,
  light: Vec3,
  axis: number,
  flush: boolean,
  opaqueAt: OpaqueAt,
): Shades {
  const u = axis === 0 ? 1 : 0;
  const v = axis === 2 ? 1 : 2;
  const probe: Vec3 = [0, 0, 0];
  const at = (du: number, dv: number) => {
    probe[0] = light[0];
    probe[1] = light[1];
    probe[2] = light[2];
    probe[u] += du;
    probe[v] += dv;
    return opaqueAt(probe[0], probe[1], probe[2]);
  };
  const shade = (blocked: boolean) => (blocked ? BLOCKED : OPEN);
  const center = flush ? shade(at(0, 0)) : OPEN;
  let corner = 0;
  for (let dv = -1; dv <= 1; dv += 2) {
    for (let du = -1; du <= 1; du += 2) {
      const side1 = at(du, 0);
      const side2 = at(0, dv);
      const blocked = (side1 && side2) || at(du, dv);
      out[corner] = (center + shade(side1) + shade(side2) + shade(blocked)) / 4;
      corner++;
    }
  }
  return out;
}

export function shadeAt(
  shades: Shades,
  axis: number,
  x: number,
  y: number,
  z: number,
): number {
  const fu = clamp01(axis === 0 ? y : x);
  const fv = clamp01(axis === 2 ? y : z);
  return (
    shades[0] * (1 - fu) * (1 - fv) +
    shades[1] * fu * (1 - fv) +
    shades[2] * (1 - fu) * fv +
    shades[3] * fu * fv
  );
}

export function occludeMesh(
  mesh: Mesh,
  pos: BlockPos,
  opaqueAt: OpaqueAt,
): void {
  const shades: Shades = [OPEN, OPEN, OPEN, OPEN];
  for (const quad of mesh.quads) {
    const normal = quad.v1.normal;
    if (!normal) continue;
    const n = normal.components();
    const axis = alignedAxis(n[0], n[1], n[2]);
    if (axis === NOT_ALIGNED) continue;
    const sign = n[axis] > 0 ? 1 : -1;
    const boundary = pos[axis] + (sign > 0 ? 1 : 0);
    const flush = quad
      .vertices()
      .every((vertex) => isFlush(vertex.pos.components()[axis], boundary));
    const light: Vec3 = [pos[0], pos[1], pos[2]];
    if (flush) light[axis] += sign;
    cornerShades(shades, light, axis, flush, opaqueAt);
    quad.forEach((vertex) => {
      const point = vertex.pos.components();
      vertex.normal = normal.scale(
        shadeAt(
          shades,
          axis,
          point[0] - pos[0],
          point[1] - pos[1],
          point[2] - pos[2],
        ),
      );
    });
  }
}

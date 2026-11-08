import type { BlockPos } from "deepslate/core";
import type { Mesh } from "deepslate/render";
import type { OpaqueAt } from "./types";

const OPEN = 1;
const BLOCKED = 0.2;
const FLUSH = 1e-3;
const AXIS = 0.99;

export function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function cornerShades(
  light: [number, number, number],
  u: number,
  v: number,
  flush: boolean,
  opaqueAt: OpaqueAt,
): [number, number, number, number] {
  const at = (du: number, dv: number) => {
    const probe: [number, number, number] = [...light];
    probe[u] += du;
    probe[v] += dv;
    return opaqueAt(probe[0], probe[1], probe[2]);
  };
  const shade = (blocked: boolean) => (blocked ? BLOCKED : OPEN);
  const center = flush ? shade(at(0, 0)) : OPEN;
  const shades: number[] = [];
  for (const dv of [-1, 1]) {
    for (const du of [-1, 1]) {
      const side1 = at(du, 0);
      const side2 = at(0, dv);
      const corner = (side1 && side2) || at(du, dv);
      shades.push((center + shade(side1) + shade(side2) + shade(corner)) / 4);
    }
  }
  return shades as [number, number, number, number];
}

/** Scales each vertex normal of the block's mesh by the game's smooth lighting value, 1 in the open down to 0.4 in a corner. */
export function occludeMesh(
  mesh: Mesh,
  pos: BlockPos,
  opaqueAt: OpaqueAt,
): void {
  for (const quad of mesh.quads) {
    const normal = quad.v1.normal;
    if (!normal) continue;
    const n = normal.components();
    const axis = n.findIndex((part) => Math.abs(part) > AXIS);
    if (axis < 0) continue;
    const sign = n[axis] > 0 ? 1 : -1;
    const u = axis === 0 ? 1 : 0;
    const v = axis === 2 ? 1 : 2;
    const boundary = pos[axis] + (sign > 0 ? 1 : 0);
    const flush = quad
      .vertices()
      .every(
        (vertex) => Math.abs(vertex.pos.components()[axis] - boundary) < FLUSH,
      );
    const light: [number, number, number] = [pos[0], pos[1], pos[2]];
    if (flush) light[axis] += sign;
    const shades = cornerShades(light, u, v, flush, opaqueAt);
    quad.forEach((vertex) => {
      const point = vertex.pos.components();
      const fu = clamp01(point[u] - pos[u]);
      const fv = clamp01(point[v] - pos[v]);
      const shade =
        shades[0] * (1 - fu) * (1 - fv) +
        shades[1] * fu * (1 - fv) +
        shades[2] * (1 - fu) * fv +
        shades[3] * fu * fv;
      vertex.normal = normal.scale(shade);
    });
  }
}

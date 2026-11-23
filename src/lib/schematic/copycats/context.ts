import type { Cull } from "deepslate/render";
import {
  add,
  Box,
  dot,
  EPSILON,
  lightFace,
  NORMALS,
  sub,
  type Assembly,
  type Face,
  type Faces,
  type Piece,
  type Properties,
  type Source,
  type Vtx,
} from "./geometry";
import type { Vec3 } from "../vectors";

export type QuadTransform = (piece: Piece) => boolean;
export type Kind = (props: Properties, part: string, context: Context) => void;

function uvMap(vertices: Vtx[]): (p: Vec3) => [number, number] {
  const origin = vertices[0].pos;
  const [u0, v0] = vertices[0].uv;
  const e1 = sub(vertices[1].pos, origin);
  const e2 = sub(vertices[3].pos, origin);
  const l1 = dot(e1, e1);
  const l2 = dot(e2, e2);
  const du1 = vertices[1].uv[0] - u0;
  const dv1 = vertices[1].uv[1] - v0;
  const du2 = vertices[3].uv[0] - u0;
  const dv2 = vertices[3].uv[1] - v0;
  return (p) => {
    const d = sub(p, origin);
    const s = l1 > 0 ? dot(d, e1) / l1 : 0;
    const t = l2 > 0 ? dot(d, e2) / l2 : 0;
    return [u0 + s * du1 + t * du2, v0 + s * dv1 + t * dv2];
  };
}

function cropAndMove(source: Source, crop: Box, move: Vec3): Piece {
  const uvAt = uvMap(source.v);
  const v = source.v.map(({ pos }) => {
    const clamped: Vec3 = [
      Math.min(crop.max[0], Math.max(crop.min[0], pos[0])),
      Math.min(crop.max[1], Math.max(crop.min[1], pos[1])),
      Math.min(crop.max[2], Math.max(crop.min[2], pos[2])),
    ];
    return { pos: add(clamped, move), uv: uvAt(clamped) };
  });
  return { v, limit: source.limit, color: source.color, noCull: false };
}

function copyOf(source: Source): Piece {
  return {
    v: source.v.map(({ pos, uv }) => ({ pos: [...pos], uv: [...uv] })),
    limit: source.limit,
    color: source.color,
    noCull: false,
  };
}

function isOnBoundary(piece: Piece, face: Face): boolean {
  const normal = NORMALS[face];
  const axis = normal[1] !== 0 ? 1 : normal[0] !== 0 ? 0 : 2;
  const target = normal[axis] > 0 ? 1 : 0;
  return piece.v.every(
    (vertex) => Math.abs(vertex.pos[axis] - target) <= EPSILON,
  );
}

export const noCull: QuadTransform = (piece) => {
  piece.noCull = true;
  return true;
};

export function slope(
  face: Face,
  height: (a: number, b: number) => number,
): QuadTransform {
  const normal = NORMALS[face];
  const axis = normal[1] !== 0 ? 1 : normal[0] !== 0 ? 0 : 2;
  const positive = normal[axis] > 0;
  return (piece) => {
    for (const vertex of piece.v) {
      const [x, y, z] = vertex.pos;
      const [a, b] = axis === 0 ? [y, z] : axis === 1 ? [x, z] : [x, y];
      let output = height(a * 16, b * 16) / 16;
      if (Math.abs(output) < EPSILON) output = EPSILON;
      vertex.pos[axis] = positive
        ? vertex.pos[axis] * output
        : 1 - output * (1 - vertex.pos[axis]);
    }
    return true;
  };
}

export function updateUV(...transforms: QuadTransform[]): QuadTransform {
  return (piece) => {
    const before = piece.v.map(({ pos, uv }) => ({
      pos: [...pos] as Vec3,
      uv: [...uv] as [number, number],
    }));
    for (const transform of transforms) transform(piece);
    const uvAt = uvMap(before);
    for (const vertex of piece.v) vertex.uv = uvAt(vertex.pos);
    return true;
  };
}

export function scale(pivot: Vec3, by: Vec3): QuadTransform {
  return (piece) => {
    for (const vertex of piece.v) {
      const d = sub(vertex.pos, pivot);
      vertex.pos = add(pivot, [d[0] * by[0], d[1] * by[1], d[2] * by[2]]);
    }
    return true;
  };
}

export function rotate(pivot: Vec3, degrees: Vec3): QuadTransform {
  return (piece) => {
    for (const vertex of piece.v) {
      let [x, y, z] = sub(vertex.pos, pivot);
      for (const [axis, angle] of degrees.entries()) {
        if (angle === 0) continue;
        const sin = Math.sin((angle / 180) * Math.PI);
        const cos = Math.cos((angle / 180) * Math.PI);
        if (axis === 0) [y, z] = [y * cos - z * sin, z * cos + y * sin];
        else if (axis === 1) [x, z] = [x * cos + z * sin, z * cos - x * sin];
        else [x, y] = [x * cos - y * sin, y * cos + x * sin];
      }
      vertex.pos = add(pivot, [x, y, z]);
    }
    return true;
  };
}

export class Context {
  constructor(
    private readonly source: Source[],
    private readonly out: Piece[],
    private readonly hidden: Cull,
    private readonly boxes: Box[],
  ) {}

  piece(
    transform: Assembly,
    offset: Vec3,
    select: Box,
    culled: Faces,
    ...transforms: QuadTransform[]
  ) {
    const crop = transform.box(select);
    const move = sub(transform.point(offset), transform.point(select.min));
    const skip = transform.faces(culled);
    const from = this.out.length;
    for (const source of this.source) {
      if (skip[source.face]) continue;
      const piece = cropAndMove(source, crop, move);
      if (transforms.length > 0) {
        transform.backward(piece);
        if (!transforms.every((apply) => apply(piece))) continue;
        transform.forward(piece);
      }
      this.keep(piece);
    }
    this.bound(from);
  }

  raw(crop: Box, move: Vec3, skip: (face: Face) => boolean) {
    const from = this.out.length;
    for (const source of this.source) {
      if (skip(source.face)) continue;
      this.keep(cropAndMove(source, crop, move));
    }
    this.bound(from);
  }

  all() {
    const from = this.out.length;
    for (const source of this.source) this.keep(copyOf(source));
    this.bound(from);
  }

  private keep(piece: Piece) {
    if (!piece.noCull) {
      const face = lightFace(piece);
      if (this.hidden[face] && isOnBoundary(piece, face)) return;
    }
    this.out.push(piece);
  }

  private bound(from: number) {
    if (this.out.length === from) return;
    const min: Vec3 = [Infinity, Infinity, Infinity];
    const max: Vec3 = [-Infinity, -Infinity, -Infinity];
    for (const piece of this.out.slice(from)) {
      for (const vertex of piece.v) {
        for (let axis = 0; axis < 3; axis++) {
          min[axis] = Math.min(min[axis], vertex.pos[axis]);
          max[axis] = Math.max(max[axis], vertex.pos[axis]);
        }
      }
    }
    this.boxes.push(new Box(min, max));
  }
}

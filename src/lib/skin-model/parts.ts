import type { SkinVariant } from "../generated/SkinVariant";

export const SHEET_SIDE = 64;
export const FLOATS_PER_VERTEX = 12;
export const BOX_VERTICES = 36;
export const PART_COUNT = 6;
export const LIMBS = [2, 3, 4, 5];
export const EVERY_PART: ReadonlySet<number> = new Set(
  Array.from({ length: PART_COUNT }, (_, part) => part),
);
export const FIGURE = { width: 16, height: 32 };
export const VIEW = { width: 20, height: 36 };
const HALF_PIXEL = 0.5;

export type Vector = [x: number, y: number, z: number];
export type Layer = "both" | "base" | "outer";

export interface Part {
  x: number;
  y: number;
  z: number;
  w: number;
  h: number;
  d: number;
  u: number;
  v: number;
  outerU: number;
  outerV: number;
  inflate: number;
  pivot: Vector;
  apart: Vector;
  reach: Vector | null;
}

export interface Mesh {
  vertices: Float32Array;
  inner: number;
  all: number;
}

export interface FrontPiece {
  from: [x: number, y: number, width: number, height: number];
  to: [x: number, y: number, width: number, height: number];
}

type Corner = Vector;

const SHOULDER = 22;
const HIP = 12;
const PAST_THE_END = 1.5;
const APART = 5;

const FACING: Record<string, Corner> = {
  front: [0, 0, 1],
  back: [0, 0, -1],
  right: [-1, 0, 0],
  left: [1, 0, 0],
  top: [0, 1, 0],
  bottom: [0, -1, 0],
};

export function armWidthOf(variant: SkinVariant): number {
  return variant === "slim" ? 3 : 4;
}

export function partsOf(variant: SkinVariant): Part[] {
  const arm = armWidthOf(variant);
  const limb = { h: 12, d: 4, z: -2, inflate: 0.25 };
  return [
    {
      x: -4,
      y: 24,
      z: -4,
      w: 8,
      h: 8,
      d: 8,
      u: 0,
      v: 0,
      outerU: 32,
      outerV: 0,
      inflate: 0.5,
      pivot: [0, 24, 0],
      apart: [0, APART, 0],
      reach: null,
    },
    {
      ...limb,
      x: -4,
      y: 12,
      w: 8,
      u: 16,
      v: 16,
      outerU: 16,
      outerV: 32,
      pivot: [0, 24, 0],
      apart: [0, 0, 0],
      reach: null,
    },
    {
      ...limb,
      x: -4 - arm,
      y: 12,
      w: arm,
      u: 40,
      v: 16,
      outerU: 40,
      outerV: 32,
      pivot: [-4 - arm / 2, SHOULDER, 0],
      apart: [-APART, 0, 0],
      reach: [-4 - arm / 2, 12 - PAST_THE_END, 0],
    },
    {
      ...limb,
      x: 4,
      y: 12,
      w: arm,
      u: 32,
      v: 48,
      outerU: 48,
      outerV: 48,
      pivot: [4 + arm / 2, SHOULDER, 0],
      apart: [APART, 0, 0],
      reach: [4 + arm / 2, 12 - PAST_THE_END, 0],
    },
    {
      ...limb,
      x: -4,
      y: 0,
      w: 4,
      u: 0,
      v: 16,
      outerU: 0,
      outerV: 32,
      pivot: [-2, HIP, 0],
      apart: [-APART / 2, -APART, 0],
      reach: [-2, -PAST_THE_END, 0],
    },
    {
      ...limb,
      x: 0,
      y: 0,
      w: 4,
      u: 16,
      v: 48,
      outerU: 0,
      outerV: 48,
      pivot: [2, HIP, 0],
      apart: [APART / 2, -APART, 0],
      reach: [2, -PAST_THE_END, 0],
    },
  ];
}

function boxInto(
  out: number[],
  part: Part,
  u: number,
  v: number,
  inflate: number,
) {
  const { w, h, d } = part;
  const x0 = part.x - inflate;
  const x1 = part.x + w + inflate;
  const y0 = part.y - inflate;
  const y1 = part.y + h + inflate;
  const z0 = part.z - inflate;
  const z1 = part.z + d + inflate;
  const quad = (
    corners: [Corner, Corner, Corner, Corner],
    left: number,
    top: number,
    right: number,
    bottom: number,
    facing: Corner,
  ) => {
    const [a, b, c, e] = corners;
    const points: [Corner, number, number][] = [
      [a, left, top],
      [b, right, top],
      [c, right, bottom],
      [a, left, top],
      [c, right, bottom],
      [e, left, bottom],
    ];
    for (const [corner, s, t] of points) {
      out.push(
        ...corner,
        s,
        t,
        ...facing,
        left + HALF_PIXEL,
        top + HALF_PIXEL,
        right - HALF_PIXEL,
        bottom - HALF_PIXEL,
      );
    }
  };
  quad(
    [
      [x0, y1, z1],
      [x1, y1, z1],
      [x1, y0, z1],
      [x0, y0, z1],
    ],
    u + d,
    v + d,
    u + d + w,
    v + d + h,
    FACING.front,
  );
  quad(
    [
      [x1, y1, z0],
      [x0, y1, z0],
      [x0, y0, z0],
      [x1, y0, z0],
    ],
    u + 2 * d + w,
    v + d,
    u + 2 * d + 2 * w,
    v + d + h,
    FACING.back,
  );
  quad(
    [
      [x0, y1, z0],
      [x0, y1, z1],
      [x0, y0, z1],
      [x0, y0, z0],
    ],
    u,
    v + d,
    u + d,
    v + d + h,
    FACING.right,
  );
  quad(
    [
      [x1, y1, z1],
      [x1, y1, z0],
      [x1, y0, z0],
      [x1, y0, z1],
    ],
    u + d + w,
    v + d,
    u + 2 * d + w,
    v + d + h,
    FACING.left,
  );
  quad(
    [
      [x0, y1, z0],
      [x1, y1, z0],
      [x1, y1, z1],
      [x0, y1, z1],
    ],
    u + d,
    v,
    u + d + w,
    v + d,
    FACING.top,
  );
  quad(
    [
      [x0, y0, z0],
      [x1, y0, z0],
      [x1, y0, z1],
      [x0, y0, z1],
    ],
    u + d + w,
    v,
    u + d + 2 * w,
    v + d,
    FACING.bottom,
  );
}

export function boxStartOf(part: number, outer: boolean): number {
  return ((outer ? PART_COUNT : 0) + part) * BOX_VERTICES;
}

export function meshOf(variant: SkinVariant): Mesh {
  const parts = partsOf(variant);
  const out: number[] = [];
  for (const part of parts) boxInto(out, part, part.u, part.v, 0);
  const inner = out.length / FLOATS_PER_VERTEX;
  for (const part of parts) {
    boxInto(out, part, part.outerU, part.outerV, part.inflate);
  }
  return {
    vertices: new Float32Array(out),
    inner,
    all: out.length / FLOATS_PER_VERTEX,
  };
}

export function standingOf(
  variant: SkinVariant,
): [x: number, y: number, width: number, height: number][] {
  return partsOf(variant).map((part) => [
    part.x + FIGURE.width / 2,
    FIGURE.height - part.y - part.h,
    part.w,
    part.h,
  ]);
}

export function frontOf(variant: SkinVariant): FrontPiece[] {
  const parts = partsOf(variant);
  const left = (VIEW.width - FIGURE.width) / 2 + FIGURE.width / 2;
  const top = (VIEW.height - FIGURE.height) / 2 + FIGURE.height;
  const piece = (part: Part, u: number, v: number, by: number): FrontPiece => ({
    from: [u + part.d, v + part.d, part.w, part.h],
    to: [
      left + part.x - by,
      top - part.y - part.h - by,
      part.w + 2 * by,
      part.h + 2 * by,
    ],
  });
  return [
    ...parts.map((part) => piece(part, part.u, part.v, 0)),
    ...parts.map((part) => piece(part, part.outerU, part.outerV, part.inflate)),
  ];
}

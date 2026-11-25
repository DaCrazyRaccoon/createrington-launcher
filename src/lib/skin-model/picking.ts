import { SHEET_SIDE, type Part, type Vector } from "./parts";
import {
  added,
  placedOf,
  scaled,
  taken,
  transposed,
  turnedBy,
  type Ray,
  type Stance,
} from "./pose";

export interface Picked {
  x: number;
  y: number;
  part: number;
  outer: boolean;
}

interface Entry {
  far: number;
  axis: number;
  towards: number;
  at: Vector;
}

const STRAIGHT = 1e-9;
const LAST_OF_ONE = 0.9999;
const ALPHA = 3;
const CHANNELS = 4;

function entryOf(ray: Ray, low: Vector, high: Vector): Entry | null {
  let near = -Infinity;
  let far = Infinity;
  let axis = -1;
  let towards = 0;
  for (let index = 0; index < 3; index++) {
    const from = ray.from[index];
    const along = ray.along[index];
    if (Math.abs(along) < STRAIGHT) {
      if (from < low[index] || from > high[index]) return null;
      continue;
    }
    let first = (low[index] - from) / along;
    let second = (high[index] - from) / along;
    let side = -1;
    if (first > second) {
      [first, second] = [second, first];
      side = 1;
    }
    if (first > near) {
      near = first;
      axis = index;
      towards = side;
    }
    far = Math.min(far, second);
    if (near > far) return null;
  }
  if (near <= 0 || axis < 0) return null;
  return {
    far: near,
    axis,
    towards,
    at: added(ray.from, scaled(ray.along, near)),
  };
}

function texelOf(part: Part, outer: boolean, entry: Entry): [number, number] {
  const by = outer ? part.inflate : 0;
  const u = outer ? part.outerU : part.u;
  const v = outer ? part.outerV : part.v;
  const { w, h, d } = part;
  const share = (value: number, from: number, size: number) =>
    Math.max(0, Math.min(LAST_OF_ONE, (value - (from - by)) / (size + 2 * by)));
  const across = share(entry.at[0], part.x, w);
  const up = share(entry.at[1], part.y, h);
  const deep = share(entry.at[2], part.z, d);
  const down = v + d + (1 - up) * h;
  if (entry.axis === 2) {
    return entry.towards > 0
      ? [u + d + across * w, down]
      : [u + 2 * d + w + (1 - across) * w, down];
  }
  if (entry.axis === 0) {
    return entry.towards > 0
      ? [u + d + w + (1 - deep) * d, down]
      : [u + deep * d, down];
  }
  return entry.towards > 0
    ? [u + d + across * w, v + deep * d]
    : [u + d + w + across * w, v + deep * d];
}

export function pixelUnder(
  parts: Part[],
  stance: Stance,
  ray: Ray,
  pixels: Uint8ClampedArray | null,
): Picked | null {
  let nearest: (Picked & { far: number }) | null = null;
  for (let index = 0; index < parts.length; index++) {
    const part = parts[index];
    if (!stance.shown.has(index)) continue;
    const { turn, shift } = placedOf(
      part,
      stance.aims[index] ?? null,
      stance.apart,
    );
    const back = transposed(turn);
    const local: Ray = {
      from: added(
        turnedBy(back, taken(ray.from, added(part.pivot, shift))),
        part.pivot,
      ),
      along: turnedBy(back, ray.along),
    };
    for (const outer of [false, true]) {
      if (stance.layer === (outer ? "base" : "outer")) continue;
      const by = outer ? part.inflate : 0;
      const entry = entryOf(
        local,
        [part.x - by, part.y - by, part.z - by],
        [part.x + part.w + by, part.y + part.h + by, part.z + part.d + by],
      );
      if (!entry || (nearest && nearest.far <= entry.far)) continue;
      const [across, down] = texelOf(part, outer, entry);
      const x = Math.floor(across);
      const y = Math.floor(down);
      const empty =
        outer &&
        stance.layer === "both" &&
        pixels !== null &&
        pixels[(y * SHEET_SIDE + x) * CHANNELS + ALPHA] === 0;
      if (!empty) nearest = { x, y, part: index, outer, far: entry.far };
    }
  }
  if (!nearest) return null;
  const { x, y, part, outer } = nearest;
  return { x, y, part, outer };
}

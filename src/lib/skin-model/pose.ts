import type { Layer, Part, Vector } from "./parts";

export type Matrix = number[];
export type Spot = [x: number, y: number];

export interface Stance {
  shown: ReadonlySet<number>;
  layer: Layer;
  apart: number;
  aims: readonly (Vector | null)[];
}

export interface Camera {
  yaw: number;
  pitch: number;
  zoom: number;
  pan: Spot;
  centre: Vector;
  fit: number;
}

export interface Ray {
  from: Vector;
  along: Vector;
}

export interface Placed {
  turn: Matrix;
  shift: Vector;
}

export interface Framing {
  centre: Vector;
  fit: number;
}

export const EYE = 74;
export const UPRIGHT: Matrix = [1, 0, 0, 0, 1, 0, 0, 0, 1];
export const AT_REST: Vector = [0, -1, 0];
export const FRONT = { yaw: -0.5, pitch: 0.12 };
export const STANDING_CENTRE: Vector = [0, 16, 0];
export const CLOSEST = 8;
export const FURTHEST = 0.5;

const WIDEST_FIT = 0.56;
const STANDING_SIZE = 3.5;
const FILLED = 0.78;
const ROOM_AROUND = 0.5;
const SNAPS_FROM = 0.992;
const OPPOSITE = -0.9999;
const WHOLE_TURN = Math.PI * 2;

export function added(one: Vector, other: Vector): Vector {
  return [one[0] + other[0], one[1] + other[1], one[2] + other[2]];
}

export function taken(one: Vector, other: Vector): Vector {
  return [one[0] - other[0], one[1] - other[1], one[2] - other[2]];
}

export function scaled(vector: Vector, by: number): Vector {
  return [vector[0] * by, vector[1] * by, vector[2] * by];
}

export function dotOf(one: Vector, other: Vector): number {
  return one[0] * other[0] + one[1] * other[1] + one[2] * other[2];
}

export function unitOf(vector: Vector): Vector {
  const length = Math.hypot(...vector) || 1;
  return [vector[0] / length, vector[1] / length, vector[2] / length];
}

export function turnedBy(matrix: Matrix, vector: Vector): Vector {
  return [
    matrix[0] * vector[0] + matrix[1] * vector[1] + matrix[2] * vector[2],
    matrix[3] * vector[0] + matrix[4] * vector[1] + matrix[5] * vector[2],
    matrix[6] * vector[0] + matrix[7] * vector[1] + matrix[8] * vector[2],
  ];
}

export function transposed(matrix: Matrix): Matrix {
  return [
    matrix[0],
    matrix[3],
    matrix[6],
    matrix[1],
    matrix[4],
    matrix[7],
    matrix[2],
    matrix[5],
    matrix[8],
  ];
}

function productOf(one: Matrix, other: Matrix): Matrix {
  const out: number[] = [];
  for (let row = 0; row < 3; row++) {
    for (let column = 0; column < 3; column++) {
      out.push(
        one[row * 3] * other[column] +
          one[row * 3 + 1] * other[3 + column] +
          one[row * 3 + 2] * other[6 + column],
      );
    }
  }
  return out;
}

export function lookOf(yaw: number, pitch: number): Matrix {
  const cy = Math.cos(yaw);
  const sy = Math.sin(yaw);
  const cx = Math.cos(pitch);
  const sx = Math.sin(pitch);
  return productOf(
    [1, 0, 0, 0, cx, -sx, 0, sx, cx],
    [cy, 0, sy, 0, 1, 0, -sy, 0, cy],
  );
}

export function swingTo(aim: Vector): Matrix {
  const along = -aim[1];
  if (along < OPPOSITE) return [1, 0, 0, 0, -1, 0, 0, 0, -1];
  const x = -aim[2];
  const z = aim[0];
  const by = 1 / (1 + along);
  return [
    1 - by * z * z,
    -z,
    by * z * x,
    z,
    1 - by * (z * z + x * x),
    -x,
    by * x * z,
    x,
    1 - by * x * x,
  ];
}

export function isAtRest(aim: Vector | null): boolean {
  return aim === null || aim === AT_REST || dotOf(aim, AT_REST) > 0.99999;
}

export function placedOf(
  part: Part,
  aim: Vector | null,
  apart: number,
): Placed {
  return {
    turn: aim && part.reach ? swingTo(aim) : UPRIGHT,
    shift: scaled(part.apart, apart),
  };
}

export function standingFit(aspect: number): number {
  return (STANDING_SIZE / EYE) * Math.min(1, aspect / WIDEST_FIT);
}

export function framingOf(
  parts: Part[],
  shown: ReadonlySet<number>,
  apart: number,
  aspect: number,
): Framing {
  const low: Vector = [Infinity, Infinity, Infinity];
  const high: Vector = [-Infinity, -Infinity, -Infinity];
  parts.forEach((part, index) => {
    if (!shown.has(index)) return;
    const shift = scaled(part.apart, apart);
    const from = [part.x, part.y, part.z];
    const size = [part.w, part.h, part.d];
    for (let axis = 0; axis < 3; axis++) {
      low[axis] = Math.min(low[axis], from[axis] - ROOM_AROUND + shift[axis]);
      high[axis] = Math.max(
        high[axis],
        from[axis] + size[axis] + ROOM_AROUND + shift[axis],
      );
    }
  });
  if (low[0] === Infinity) {
    return { centre: STANDING_CENTRE, fit: standingFit(aspect) };
  }
  const tall = (high[1] - low[1]) / 2;
  const wide = Math.hypot((high[0] - low[0]) / 2, (high[2] - low[2]) / 2);
  return {
    centre: [
      (low[0] + high[0]) / 2,
      (low[1] + high[1]) / 2,
      (low[2] + high[2]) / 2,
    ],
    fit: Math.min(FILLED / tall, (FILLED * aspect) / wide),
  };
}

export function rayThrough(camera: Camera, aspect: number, [x, y]: Spot): Ray {
  const size = camera.fit * camera.zoom;
  const back = transposed(lookOf(camera.yaw, camera.pitch));
  const from = added(turnedBy(back, [0, 0, EYE]), camera.centre);
  const through = added(
    turnedBy(back, [
      ((x - camera.pan[0]) * aspect) / size,
      (y - camera.pan[1]) / size,
      0,
    ]),
    camera.centre,
  );
  return { from, along: taken(through, from) };
}

export function spotOf(camera: Camera, aspect: number, point: Vector): Spot {
  const seen = turnedBy(
    lookOf(camera.yaw, camera.pitch),
    taken(point, camera.centre),
  );
  const depth = (EYE - seen[2]) / EYE;
  const size = camera.fit * camera.zoom;
  return [
    (size * seen[0]) / aspect / depth + camera.pan[0],
    (size * seen[1]) / depth + camera.pan[1],
  ];
}

export function handOf(
  part: Part,
  aim: Vector | null,
  apart: number,
): Vector | null {
  if (!part.reach) return null;
  const { turn, shift } = placedOf(part, aim, apart);
  return added(
    added(turnedBy(turn, taken(part.reach, part.pivot)), part.pivot),
    shift,
  );
}

export function aimUnder(
  part: Part,
  apart: number,
  ray: Ray,
  now: Vector,
): Vector {
  if (!part.reach) return AT_REST;
  const along = unitOf(ray.along);
  const joint = added(part.pivot, scaled(part.apart, apart));
  const reach = Math.hypot(...taken(part.reach, part.pivot));
  const to = taken(joint, ray.from);
  const near = dotOf(to, along);
  const inside = reach * reach - (dotOf(to, to) - near * near);
  const aimAt = (far: number) =>
    unitOf(taken(added(ray.from, scaled(along, far)), joint));
  const reached = inside > 0 ? Math.sqrt(inside) : 0;
  const front = aimAt(near - reached);
  const behind = aimAt(near + reached);
  const aim = dotOf(behind, now) > dotOf(front, now) ? behind : front;
  return dotOf(aim, AT_REST) > SNAPS_FROM ? AT_REST : aim;
}

export function nearerTo(now: Vector, want: Vector, part: number): Vector {
  const next = unitOf(added(now, scaled(taken(want, now), part)));
  return dotOf(next, want) > 0.99995 ? want : next;
}

export function zoomedAbout(
  camera: Camera,
  factor: number,
  about: Spot,
): Camera {
  const zoom = Math.max(FURTHEST, Math.min(CLOSEST, camera.zoom * factor));
  const kept = zoom / camera.zoom;
  const pan: Spot =
    zoom <= 1
      ? [0, 0]
      : [
          about[0] - (about[0] - camera.pan[0]) * kept,
          about[1] - (about[1] - camera.pan[1]) * kept,
        ];
  return { ...camera, zoom, pan };
}

export function isFramed(camera: Camera): boolean {
  return camera.zoom === 1 && camera.pan[0] === 0 && camera.pan[1] === 0;
}

export function turnFromFront(yaw: number, pitch: number): Spot {
  const around =
    ((((yaw - FRONT.yaw) % WHOLE_TURN) + WHOLE_TURN * 1.5) % WHOLE_TURN) -
    Math.PI;
  return [around, pitch - FRONT.pitch];
}

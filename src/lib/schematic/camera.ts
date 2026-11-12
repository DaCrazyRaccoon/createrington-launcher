import { mat4 } from "gl-matrix";
import type { SchematicView } from "../schematics";
import { cornersOf } from "./subLevels";
import type { Box } from "./walking";

export interface Orbit {
  kind: "orbit";
  yaw: number;
  pitch: number;
  distance: number;
}

export interface Flight {
  kind: "flight";
  yaw: number;
  pitch: number;
  position: [number, number, number];
}

export type Camera = Orbit | Flight;

export interface Headings {
  forward: [number, number, number];
  right: [number, number, number];
}

export interface Bounds {
  low: [number, number, number];
  high: [number, number, number];
}

export interface Ray {
  origin: [number, number, number];
  direction: [number, number, number];
}

export interface Pick {
  pos: [number, number, number];
  name: string;
  listedAs: string;
}

export const FIELD_OF_VIEW = (70 * Math.PI) / 180;
export const MIN_FAR = 500;
const START_YAW = 0.75;
const START_PITCH = 0.5;
const FIT = 0.72;

export function boundsOf(view: SchematicView): Bounds {
  const low: [number, number, number] = [Infinity, Infinity, Infinity];
  const high: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  for (let at = 0; at + 3 < view.blocks.length; at += 4) {
    for (let axis = 0; axis < 3; axis++) {
      const value = view.blocks[at + axis];
      low[axis] = Math.min(low[axis], value);
      high[axis] = Math.max(high[axis], value + 1);
    }
  }
  for (const part of view.subLevels) {
    if (part.blocks.length === 0) continue;
    for (const corner of cornersOf(part)) {
      for (let axis = 0; axis < 3; axis++) {
        low[axis] = Math.min(low[axis], corner[axis]);
        high[axis] = Math.max(high[axis], corner[axis]);
      }
    }
  }
  if (low[0] === Infinity) return { low: [0, 0, 0], high: [...view.size] };
  return { low, high };
}

export function centerOf(bounds: Bounds): [number, number, number] {
  return [0, 1, 2].map(
    (axis) => (bounds.low[axis] + bounds.high[axis]) / 2,
  ) as [number, number, number];
}

export function fitCamera(bounds: Bounds): Orbit {
  const sides = [0, 1, 2].map((axis) => bounds.high[axis] - bounds.low[axis]);
  const radius = Math.max(1, Math.hypot(...sides) / 2);
  return {
    kind: "orbit",
    yaw: START_YAW,
    pitch: START_PITCH,
    distance: (radius / Math.sin(FIELD_OF_VIEW / 2)) * FIT,
  };
}

export function viewMatrix(
  camera: Camera,
  center: [number, number, number],
): mat4 {
  const view = mat4.create();
  if (camera.kind === "orbit") {
    mat4.translate(view, view, [0, 0, -camera.distance]);
    mat4.rotateX(view, view, camera.pitch);
    mat4.rotateY(view, view, camera.yaw);
    mat4.translate(view, view, [-center[0], -center[1], -center[2]]);
  } else {
    const [x, y, z] = camera.position;
    mat4.rotateX(view, view, camera.pitch);
    mat4.rotateY(view, view, camera.yaw);
    mat4.translate(view, view, [-x, -y, -z]);
  }
  return view;
}

export function lookDirection(camera: {
  yaw: number;
  pitch: number;
}): [number, number, number] {
  return [
    Math.sin(camera.yaw) * Math.cos(camera.pitch),
    -Math.sin(camera.pitch),
    -Math.cos(camera.yaw) * Math.cos(camera.pitch),
  ];
}

export function headingsOf(camera: { yaw: number }): Headings {
  return {
    forward: [Math.sin(camera.yaw), 0, -Math.cos(camera.yaw)],
    right: [Math.cos(camera.yaw), 0, Math.sin(camera.yaw)],
  };
}

export function takeOff(
  orbit: Orbit,
  center: [number, number, number],
): Flight {
  const look = lookDirection(orbit);
  return {
    kind: "flight",
    yaw: orbit.yaw,
    pitch: orbit.pitch,
    position: [
      center[0] - look[0] * orbit.distance,
      center[1] - look[1] * orbit.distance,
      center[2] - look[2] * orbit.distance,
    ],
  };
}

export function approach(
  current: number,
  target: number,
  seconds: number,
  timeConstant: number,
): number {
  return current + (target - current) * (1 - Math.exp(-seconds / timeConstant));
}

export function vec3Transform(
  point: [number, number, number],
  transform: mat4,
): [number, number, number] {
  const [x, y, z] = point;
  return [
    transform[0] * x + transform[4] * y + transform[8] * z + transform[12],
    transform[1] * x + transform[5] * y + transform[9] * z + transform[13],
    transform[2] * x + transform[6] * y + transform[10] * z + transform[14],
  ];
}

export function rayOf(
  camera: Camera,
  center: [number, number, number],
  width: number,
  height: number,
  px: number,
  py: number,
): Ray {
  const inverse = mat4.invert(mat4.create(), viewMatrix(camera, center));
  if (!inverse) {
    return { origin: center, direction: lookDirection(camera) };
  }
  const half = Math.tan(FIELD_OF_VIEW / 2);
  const aspect = width / Math.max(1, height);
  const ndcX = (px / Math.max(1, width)) * 2 - 1;
  const ndcY = 1 - (py / Math.max(1, height)) * 2;
  const origin = vec3Transform([0, 0, 0], inverse);
  const ahead = vec3Transform([ndcX * half * aspect, ndcY * half, -1], inverse);
  const direction: [number, number, number] = [
    ahead[0] - origin[0],
    ahead[1] - origin[1],
    ahead[2] - origin[2],
  ];
  const length = Math.hypot(...direction) || 1;
  return {
    origin,
    direction: [
      direction[0] / length,
      direction[1] / length,
      direction[2] / length,
    ],
  };
}

function hitBox(ray: Ray, box: Box): number | null {
  let near = 0;
  let far = Infinity;
  for (let axis = 0; axis < 3; axis++) {
    const d = ray.direction[axis];
    const o = ray.origin[axis];
    if (Math.abs(d) < 1e-9) {
      if (o < box.min[axis] || o > box.max[axis]) return null;
      continue;
    }
    let enter = (box.min[axis] - o) / d;
    let leave = (box.max[axis] - o) / d;
    if (enter > leave) [enter, leave] = [leave, enter];
    near = Math.max(near, enter);
    far = Math.min(far, leave);
    if (near > far) return null;
  }
  return near;
}

export interface RayHit {
  cell: [number, number, number];
  distance: number;
}

export function castRay(
  ray: Ray,
  size: [number, number, number],
  reach: number,
  boxesAt: (x: number, y: number, z: number) => Box[],
): RayHit | null {
  const whole: Box = { min: [0, 0, 0], max: size };
  const entry = hitBox(ray, whole);
  if (entry === null || entry > reach) return null;
  const at = entry + 1e-6;
  const point = [0, 1, 2].map(
    (axis) => ray.origin[axis] + ray.direction[axis] * at,
  );
  const cell = point.map((value, axis) =>
    Math.min(size[axis] - 1, Math.max(0, Math.floor(value))),
  );
  const step = ray.direction.map((d) => (d > 0 ? 1 : d < 0 ? -1 : 0));
  const tDelta = ray.direction.map((d) =>
    d === 0 ? Infinity : Math.abs(1 / d),
  );
  const tMax = ray.direction.map((d, axis) => {
    if (d === 0) return Infinity;
    const edge = cell[axis] + (d > 0 ? 1 : 0);
    return (edge - ray.origin[axis]) / d;
  });
  let travelled = entry;
  while (travelled <= reach) {
    let nearest = Infinity;
    for (const box of boxesAt(cell[0], cell[1], cell[2])) {
      const placed: Box = {
        min: [box.min[0] + cell[0], box.min[1] + cell[1], box.min[2] + cell[2]],
        max: [box.max[0] + cell[0], box.max[1] + cell[1], box.max[2] + cell[2]],
      };
      const hit = hitBox(ray, placed);
      if (hit !== null && hit < nearest) nearest = hit;
    }
    if (nearest <= reach) {
      return { cell: [cell[0], cell[1], cell[2]], distance: nearest };
    }
    let axis = 0;
    if (tMax[1] < tMax[axis]) axis = 1;
    if (tMax[2] < tMax[axis]) axis = 2;
    travelled = tMax[axis];
    cell[axis] += step[axis];
    tMax[axis] += tDelta[axis];
    if (cell[axis] < 0 || cell[axis] >= size[axis]) return null;
  }
  return null;
}

export function farOf(camera: Camera): number {
  return camera.kind === "orbit"
    ? Math.max(MIN_FAR, camera.distance * 4)
    : MIN_FAR;
}

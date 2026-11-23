import { approach, headingsOf, type Flight, type Orbit } from "./camera";
import type { Vec3 } from "./vectors";
import {
  EYE_HEIGHT,
  GRAVITY,
  JUMP_SPEED,
  MAX_FALL_SPEED,
  moveBody,
  SNEAK_SPEED,
  SPRINT_SPEED,
  standingSpot,
  WALK_SPEED,
  type Body,
  type Solids,
} from "./walking";

export type Keys = ReadonlySet<string>;

export interface Aim {
  yaw: number;
  pitch: number;
}

export type Glide = Aim;

export interface Walker extends Aim {
  body: Body;
}

export interface OrbitDrive {
  distance: number;
  glide: Glide;
  drift: number;
  dragging: boolean;
}

export interface OrbitStep {
  orbit: Orbit;
  glide: Glide;
  moving: boolean;
}

export interface FlightStep {
  flight: Flight;
  velocity: Vec3;
  moving: boolean;
}

export interface WalkStep {
  walker: Walker;
  moving: boolean;
}

export const MOVEMENT_KEYS: Keys = new Set([
  "KeyW",
  "KeyA",
  "KeyS",
  "KeyD",
  "Space",
  "ShiftLeft",
  "ShiftRight",
  "ControlLeft",
  "ControlRight",
]);
export const NO_GLIDE: Glide = { yaw: 0, pitch: 0 };
export const MAX_PITCH = 1.5;
export const MAX_LOOK = Math.PI / 2 - 0.01;
export const MAX_GLIDE = 6;
export const MIN_DISTANCE = 2;
export const MAX_ZOOM_OUT = 4;
export const MIN_PACE = 0.1;
export const MAX_PACE = 8;
export const FLY_SPEED = 10.9;
export const SPRINT = 2;
export const STILL = 0.002;
export const HELD_STILL_MS = 80;

const TURN_PER_PIXEL = 0.01;
const LOOK_PER_PIXEL = 0.0022;
const ZOOM_PER_WHEEL = 0.0015;
const PACE_PER_WHEEL = 0.001;
const ZOOM_TIME = 0.08;
const GLIDE_TIME = 0.12;
const FLY_TIME = 0.3;
const GROUND_TIME = 0.08;
const AIR_TIME = 0.35;
const HEADROOM = 2;
const DRAG_KEPT = 0.6;
const DRAG_TAKEN = 0.4;

function clamp(value: number, limit: number): number {
  return Math.max(-limit, Math.min(limit, value));
}

function isSprinting(keys: Keys): boolean {
  return keys.has("ControlLeft") || keys.has("ControlRight");
}

function isShifting(keys: Keys): boolean {
  return keys.has("ShiftLeft") || keys.has("ShiftRight");
}

function planarInput(yaw: number, keys: Keys, pace: number): [number, number] {
  const { forward, right } = headingsOf({ yaw });
  const ahead = (keys.has("KeyW") ? 1 : 0) - (keys.has("KeyS") ? 1 : 0);
  const side = (keys.has("KeyD") ? 1 : 0) - (keys.has("KeyA") ? 1 : 0);
  const planar = Math.hypot(ahead, side) || 1;
  return [
    ((forward[0] * ahead + right[0] * side) / planar) * pace,
    ((forward[2] * ahead + right[2] * side) / planar) * pace,
  ];
}

export function stepOrbit(
  orbit: Orbit,
  drive: OrbitDrive,
  seconds: number,
): OrbitStep {
  let distance = approach(orbit.distance, drive.distance, seconds, ZOOM_TIME);
  let moving = Math.abs(distance - drive.distance) > STILL;
  if (!moving) distance = drive.distance;
  let { yaw, pitch } = orbit;
  let glide = drive.glide;
  if (!drive.dragging) {
    if (drive.drift !== 0) {
      yaw += drive.drift * seconds;
      moving = true;
    }
    if (Math.abs(glide.yaw) > STILL || Math.abs(glide.pitch) > STILL) {
      yaw += glide.yaw * seconds;
      pitch = clamp(pitch + glide.pitch * seconds, MAX_PITCH);
      const decay = Math.exp(-seconds / GLIDE_TIME);
      glide = { yaw: glide.yaw * decay, pitch: glide.pitch * decay };
      moving = true;
    } else {
      glide = NO_GLIDE;
    }
  }
  return { orbit: { kind: "orbit", yaw, pitch, distance }, glide, moving };
}

export function stepFlight(
  flight: Flight,
  velocity: Vec3,
  keys: Keys,
  pace: number,
  seconds: number,
): FlightStep {
  const speed = FLY_SPEED * pace * (isSprinting(keys) ? SPRINT : 1);
  const [x, z] = planarInput(flight.yaw, keys, speed);
  const rise = (keys.has("Space") ? 1 : 0) - (isShifting(keys) ? 1 : 0);
  const wanted: Vec3 = [x, rise * speed, z];
  const next: Vec3 = [0, 0, 0];
  const position: Vec3 = [...flight.position];
  for (let axis = 0; axis < 3; axis++) {
    next[axis] = approach(velocity[axis], wanted[axis], seconds, FLY_TIME);
    position[axis] += next[axis] * seconds;
  }
  const moving = keys.size > 0 || Math.hypot(...next) > STILL;
  return {
    flight: { ...flight, position },
    velocity: moving ? next : [0, 0, 0],
    moving,
  };
}

export function stepWalk(
  walker: Walker,
  keys: Keys,
  solids: Solids,
  seconds: number,
): WalkStep {
  const { body } = walker;
  const pace = isSprinting(keys)
    ? SPRINT_SPEED
    : isShifting(keys)
      ? SNEAK_SPEED
      : WALK_SPEED;
  const [wantedX, wantedZ] = planarInput(walker.yaw, keys, pace);
  const ease = body.onGround ? GROUND_TIME : AIR_TIME;
  const x = approach(body.velocity[0], wantedX, seconds, ease);
  const z = approach(body.velocity[2], wantedZ, seconds, ease);
  const up = body.onGround && keys.has("Space") ? JUMP_SPEED : body.velocity[1];
  const y = Math.max(-MAX_FALL_SPEED, up - GRAVITY * seconds);
  const moved = moveBody(
    { ...body, velocity: [x, y, z] },
    [x * seconds, y * seconds, z * seconds],
    solids,
  );
  const moving =
    keys.size > 0 ||
    !moved.onGround ||
    Math.hypot(moved.velocity[0], moved.velocity[2]) > STILL;
  return { walker: { ...walker, body: moved }, moving };
}

export function turnedOrbit(orbit: Orbit, dx: number, dy: number): Orbit {
  return {
    ...orbit,
    yaw: orbit.yaw + dx * TURN_PER_PIXEL,
    pitch: clamp(orbit.pitch + dy * TURN_PER_PIXEL, MAX_PITCH),
  };
}

export function glideOfDrag(
  glide: Glide,
  dx: number,
  dy: number,
  seconds: number,
): Glide {
  if (seconds <= 0) return glide;
  return {
    yaw: DRAG_KEPT * glide.yaw + (DRAG_TAKEN * (dx * TURN_PER_PIXEL)) / seconds,
    pitch:
      DRAG_KEPT * glide.pitch + (DRAG_TAKEN * (dy * TURN_PER_PIXEL)) / seconds,
  };
}

export function glideOnRelease(glide: Glide, restedMs: number): Glide {
  if (restedMs > HELD_STILL_MS) return NO_GLIDE;
  return {
    yaw: clamp(glide.yaw, MAX_GLIDE),
    pitch: clamp(glide.pitch, MAX_GLIDE),
  };
}

export function lookedAround<T extends Aim>(aim: T, dx: number, dy: number): T {
  return {
    ...aim,
    yaw: aim.yaw + dx * LOOK_PER_PIXEL,
    pitch: clamp(aim.pitch + dy * LOOK_PER_PIXEL, MAX_LOOK),
  };
}

export function zoomedBy(
  distance: number,
  wheel: number,
  fitted: number,
): number {
  return Math.max(
    MIN_DISTANCE,
    Math.min(
      fitted * MAX_ZOOM_OUT,
      distance * Math.exp(wheel * ZOOM_PER_WHEEL),
    ),
  );
}

export function pacedBy(pace: number, wheel: number): number {
  return Math.max(
    MIN_PACE,
    Math.min(MAX_PACE, pace * Math.exp(-wheel * PACE_PER_WHEEL)),
  );
}

export function eyeOf(walker: Walker): Vec3 {
  const [x, y, z] = walker.body.feet;
  return [x, y + EYE_HEIGHT, z];
}

export function landed(
  eye: Vec3,
  aim: Aim,
  solids: Solids,
  height: number,
): Walker {
  const feet: Vec3 = [eye[0], eye[1] - EYE_HEIGHT, eye[2]];
  return {
    yaw: aim.yaw,
    pitch: aim.pitch,
    body: {
      feet: standingSpot(feet, solids, height + HEADROOM),
      velocity: [0, 0, 0],
      onGround: false,
    },
  };
}

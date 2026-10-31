export type Vec3 = [number, number, number];

export interface Box {
  min: Vec3;
  max: Vec3;
}

export interface Body {
  feet: Vec3;
  velocity: Vec3;
  onGround: boolean;
}

export type Solids = (min: Vec3, max: Vec3) => Box[];

export const BODY_WIDTH = 0.6;
export const BODY_HEIGHT = 1.8;
export const EYE_HEIGHT = 1.62;
export const STEP_HEIGHT = 0.6;
export const WALK_SPEED = 4.317;
export const SPRINT_SPEED = 5.612;
export const SNEAK_SPEED = 1.31;
export const JUMP_SPEED = 9;
export const GRAVITY = 32;
export const MAX_FALL_SPEED = 60;

const SKIN = 1e-6;

export function bodyBox(feet: Vec3): Box {
  const half = BODY_WIDTH / 2;
  return {
    min: [feet[0] - half, feet[1], feet[2] - half],
    max: [feet[0] + half, feet[1] + BODY_HEIGHT, feet[2] + half],
  };
}

function overlapsOthers(a: Box, b: Box, axis: number): boolean {
  for (let other = 0; other < 3; other++) {
    if (other === axis) continue;
    if (
      a.max[other] <= b.min[other] + SKIN ||
      a.min[other] >= b.max[other] - SKIN
    ) {
      return false;
    }
  }
  return true;
}

export function sweep(
  box: Box,
  axis: number,
  delta: number,
  solids: Box[],
): number {
  let allowed = delta;
  for (const solid of solids) {
    if (!overlapsOthers(box, solid, axis)) continue;
    if (delta > 0 && box.max[axis] <= solid.min[axis] + SKIN) {
      allowed = Math.min(allowed, solid.min[axis] - box.max[axis]);
    } else if (delta < 0 && box.min[axis] >= solid.max[axis] - SKIN) {
      allowed = Math.max(allowed, solid.max[axis] - box.min[axis]);
    }
  }
  return allowed;
}

function shifted(box: Box, axis: number, by: number): Box {
  const min: Vec3 = [...box.min];
  const max: Vec3 = [...box.max];
  min[axis] += by;
  max[axis] += by;
  return { min, max };
}

function reach(box: Box, wanted: Vec3): [Vec3, Vec3] {
  const span = STEP_HEIGHT + 1;
  return [
    [
      box.min[0] + Math.min(0, wanted[0]) - 1,
      box.min[1] + Math.min(0, wanted[1]) - span,
      box.min[2] + Math.min(0, wanted[2]) - 1,
    ],
    [
      box.max[0] + Math.max(0, wanted[0]) + 1,
      box.max[1] + Math.max(0, wanted[1]) + span,
      box.max[2] + Math.max(0, wanted[2]) + 1,
    ],
  ];
}

function slide(
  box: Box,
  wanted: Vec3,
  solids: Box[],
): { box: Box; moved: Vec3 } {
  const moved: Vec3 = [0, 0, 0];
  let at = box;
  for (const axis of [1, 0, 2]) {
    if (wanted[axis] === 0) continue;
    const allowed = sweep(at, axis, wanted[axis], solids);
    at = shifted(at, axis, allowed);
    moved[axis] = allowed;
  }
  return { box: at, moved };
}

function planar(moved: Vec3): number {
  return moved[0] * moved[0] + moved[2] * moved[2];
}

export function moveBody(body: Body, wanted: Vec3, solids: Solids): Body {
  const start = bodyBox(body.feet);
  const [low, high] = reach(start, wanted);
  const nearby = solids(low, high);
  let { box, moved } = slide(start, wanted, nearby);
  const wantedPlanar = planar(wanted);
  if (
    wantedPlanar > 0 &&
    planar(moved) < wantedPlanar - SKIN &&
    (body.onGround || wanted[1] <= 0)
  ) {
    const lifted = shifted(start, 1, sweep(start, 1, STEP_HEIGHT, nearby));
    const stepped = slide(lifted, [wanted[0], 0, wanted[2]], nearby);
    const down = sweep(stepped.box, 1, -(lifted.min[1] - start.min[1]), nearby);
    const landed = shifted(stepped.box, 1, down);
    if (planar(stepped.moved) > planar(moved) + SKIN) {
      box = landed;
      moved = [
        stepped.moved[0],
        landed.min[1] - start.min[1],
        stepped.moved[2],
      ];
    }
  }
  const half = BODY_WIDTH / 2;
  const feet: Vec3 = [box.min[0] + half, box.min[1], box.min[2] + half];
  const velocity: Vec3 = [...body.velocity];
  for (let axis = 0; axis < 3; axis++) {
    const blocked =
      wanted[axis] !== 0 && Math.abs(moved[axis] - wanted[axis]) > SKIN;
    if (blocked && axis !== 1) velocity[axis] = 0;
    if (blocked && axis === 1) velocity[1] = 0;
  }
  const onGround = wanted[1] < 0 && moved[1] > wanted[1] + SKIN;
  return { feet, velocity, onGround };
}

export function standingSpot(
  feet: Vec3,
  solids: Solids,
  ceiling: number,
): Vec3 {
  const spot: Vec3 = [feet[0], Math.max(0, feet[1]), feet[2]];
  for (let tries = 0; tries < 512 && spot[1] <= ceiling; tries++) {
    const box = bodyBox(spot);
    const blocking = solids(box.min, box.max).some(
      (solid) =>
        overlapsOthers(box, solid, 1) &&
        box.max[1] > solid.min[1] + SKIN &&
        box.min[1] < solid.max[1] - SKIN,
    );
    if (!blocking) return spot;
    spot[1] = Math.floor(spot[1]) + 1;
  }
  return spot;
}

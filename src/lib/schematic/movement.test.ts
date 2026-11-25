import { describe, expect, it } from "vitest";
import type { Flight, Orbit } from "./camera";
import {
  eyeOf,
  FLY_SPEED,
  glideOfDrag,
  glideOnRelease,
  HELD_STILL_MS,
  landed,
  lookedAround,
  MAX_GLIDE,
  MAX_LOOK,
  MAX_PACE,
  MAX_PITCH,
  MAX_ZOOM_OUT,
  MIN_DISTANCE,
  MIN_PACE,
  NO_GLIDE,
  pacedBy,
  SPRINT,
  stepFlight,
  stepOrbit,
  stepWalk,
  turnedOrbit,
  zoomedBy,
  type OrbitDrive,
  type Walker,
} from "./movement";
import type { Box, Vec3 } from "./vectors";
import {
  EYE_HEIGHT,
  JUMP_SPEED,
  MAX_FALL_SPEED,
  SNEAK_SPEED,
  SPRINT_SPEED,
  WALK_SPEED,
  type Solids,
} from "./walking";

const FRAME = 1 / 60;
const ORBIT: Orbit = { kind: "orbit", yaw: 0.75, pitch: 0.5, distance: 20 };
const AT_REST: OrbitDrive = {
  distance: 20,
  glide: NO_GLIDE,
  drift: 0,
  dragging: false,
};
const FLIGHT: Flight = {
  kind: "flight",
  yaw: 0,
  pitch: 0,
  position: [0, 5, 0],
};
const FLOOR: Box = { min: [-100, -1, -100], max: [100, 0, 100] };
const WALL: Box = { min: [-100, 0, -3], max: [100, 10, -2] };

const floor: Solids = () => [FLOOR];
const nothing: Solids = () => [];

function keys(...held: string[]): Set<string> {
  return new Set(held);
}

function standing(feet: Vec3 = [0, 0, 0]): Walker {
  return {
    yaw: 0,
    pitch: 0,
    body: { feet, velocity: [0, 0, 0], onGround: true },
  };
}

function walked(
  walker: Walker,
  held: Set<string>,
  solids: Solids,
  frames: number,
): Walker {
  let now = walker;
  for (let frame = 0; frame < frames; frame++) {
    now = stepWalk(now, held, solids, FRAME).walker;
  }
  return now;
}

function flown(held: Set<string>, pace: number, frames: number) {
  let flight = FLIGHT;
  let velocity: Vec3 = [0, 0, 0];
  let moving = false;
  for (let frame = 0; frame < frames; frame++) {
    ({ flight, velocity, moving } = stepFlight(
      flight,
      velocity,
      held,
      pace,
      FRAME,
    ));
  }
  return { flight, velocity, moving };
}

describe("stepOrbit", () => {
  it("stays where it is with nothing asked of it", () => {
    const step = stepOrbit(ORBIT, AT_REST, FRAME);
    expect(step.orbit).toEqual(ORBIT);
    expect(step.glide).toEqual(NO_GLIDE);
    expect(step.moving).toBe(false);
  });

  it("eases toward the distance the wheel asked for, then lands on it", () => {
    const drive = { ...AT_REST, distance: 10 };
    const first = stepOrbit(ORBIT, drive, FRAME);
    expect(first.orbit.distance).toBeLessThan(20);
    expect(first.orbit.distance).toBeGreaterThan(10);
    expect(first.moving).toBe(true);
    let orbit = first.orbit;
    let moving = true;
    for (let frame = 0; frame < 120 && moving; frame++) {
      ({ orbit, moving } = stepOrbit(orbit, drive, FRAME));
    }
    expect(moving).toBe(false);
    expect(orbit.distance).toBe(10);
  });

  it("glides on after a drag and slows down", () => {
    const drive = { ...AT_REST, glide: { yaw: 2, pitch: -1 } };
    const step = stepOrbit(ORBIT, drive, FRAME);
    expect(step.orbit.yaw).toBeCloseTo(0.75 + 2 * FRAME);
    expect(step.orbit.pitch).toBeCloseTo(0.5 - FRAME);
    expect(step.glide.yaw).toBeLessThan(2);
    expect(step.glide.yaw).toBeGreaterThan(1.5);
    expect(step.glide.pitch / step.glide.yaw).toBeCloseTo(-0.5);
    expect(step.moving).toBe(true);
  });

  it("comes to rest once the glide is too slow to see", () => {
    let orbit = ORBIT;
    let glide = { yaw: 3, pitch: 0 };
    let moving = true;
    let frames = 0;
    while (moving && frames < 600) {
      ({ orbit, glide, moving } = stepOrbit(
        orbit,
        { ...AT_REST, glide },
        FRAME,
      ));
      frames++;
    }
    expect(frames).toBeLessThan(120);
    expect(glide).toEqual(NO_GLIDE);
    expect(orbit.yaw).toBeGreaterThan(0.75);
  });

  it("never tips over the top", () => {
    const step = stepOrbit(
      { ...ORBIT, pitch: 1.49 },
      { ...AT_REST, glide: { yaw: 0, pitch: 6 } },
      FRAME,
    );
    expect(step.orbit.pitch).toBe(MAX_PITCH);
  });

  it("turns slowly for the cinematic camera", () => {
    const step = stepOrbit(ORBIT, { ...AT_REST, drift: 0.16 }, 0.5);
    expect(step.orbit.yaw).toBeCloseTo(0.75 + 0.08);
    expect(step.moving).toBe(true);
  });

  it("leaves the turning to the hand while it drags", () => {
    const glide = { yaw: 2, pitch: 1 };
    const step = stepOrbit(
      ORBIT,
      { ...AT_REST, glide, drift: 0.16, dragging: true },
      FRAME,
    );
    expect(step.orbit).toEqual(ORBIT);
    expect(step.glide).toBe(glide);
    expect(step.moving).toBe(false);
  });
});

describe("stepFlight", () => {
  it("hangs in the air with no key held", () => {
    const step = stepFlight(FLIGHT, [0, 0, 0], keys(), 1, FRAME);
    expect(step.flight).toEqual(FLIGHT);
    expect(step.velocity).toEqual([0, 0, 0]);
    expect(step.moving).toBe(false);
  });

  it("speeds up to its pace along the way it faces", () => {
    const { flight, velocity, moving } = flown(keys("KeyW"), 1, 300);
    expect(velocity[2]).toBeCloseTo(-FLY_SPEED, 2);
    expect(velocity[0]).toBeCloseTo(0);
    expect(flight.position[2]).toBeLessThan(-40);
    expect(flight.position[1]).toBe(5);
    expect(moving).toBe(true);
  });

  it("starts gently", () => {
    const step = stepFlight(FLIGHT, [0, 0, 0], keys("KeyW"), 1, FRAME);
    expect(-step.velocity[2]).toBeGreaterThan(0);
    expect(-step.velocity[2]).toBeLessThan(FLY_SPEED / 10);
  });

  it("follows the yaw", () => {
    const east = { ...FLIGHT, yaw: Math.PI / 2 };
    const step = stepFlight(east, [0, 0, 0], keys("KeyW"), 1, FRAME);
    expect(step.velocity[0]).toBeGreaterThan(0);
    expect(step.velocity[2]).toBeCloseTo(0);
  });

  it("is no faster on a diagonal", () => {
    const { velocity } = flown(keys("KeyW", "KeyD"), 1, 300);
    expect(Math.hypot(velocity[0], velocity[2])).toBeCloseTo(FLY_SPEED, 2);
  });

  it("rises with Space and sinks with Shift", () => {
    expect(flown(keys("Space"), 1, 300).velocity[1]).toBeCloseTo(FLY_SPEED, 2);
    expect(flown(keys("ShiftLeft"), 1, 300).velocity[1]).toBeCloseTo(
      -FLY_SPEED,
      2,
    );
  });

  it("sprints with Ctrl and scales with the wheel's pace", () => {
    const sprint = flown(keys("KeyW", "ControlLeft"), 1, 300);
    expect(SPRINT).toBeGreaterThan(1);
    expect(sprint.velocity[2]).toBeCloseTo(-SPRINT * FLY_SPEED, 2);
    const slow = flown(keys("KeyW"), 0.5, 300);
    expect(slow.velocity[2]).toBeCloseTo(-FLY_SPEED / 2, 2);
  });

  it("coasts to a stop after the key is let go", () => {
    let flight = FLIGHT;
    let velocity: Vec3 = [0, 0, -FLY_SPEED];
    let moving = true;
    let frames = 0;
    while (moving && frames < 1200) {
      ({ flight, velocity, moving } = stepFlight(
        flight,
        velocity,
        keys(),
        1,
        FRAME,
      ));
      frames++;
    }
    expect(frames).toBeGreaterThan(30);
    expect(frames).toBeLessThan(300);
    expect(velocity).toEqual([0, 0, 0]);
    expect(flight.position[2]).toBeLessThan(-1);
  });
});

describe("stepWalk", () => {
  it("stands still on the ground", () => {
    const start = walked(standing(), keys(), floor, 5);
    const step = stepWalk(start, keys(), floor, FRAME);
    expect(step.walker.body.feet).toEqual([0, 0, 0]);
    expect(step.walker.body.onGround).toBe(true);
    expect(step.moving).toBe(false);
  });

  it("walks at walking pace, faster with Ctrl, slower with Shift", () => {
    const pace = (...held: string[]) => {
      const walker = walked(standing(), keys("KeyW", ...held), floor, 120);
      return -walker.body.velocity[2];
    };
    expect(pace()).toBeCloseTo(WALK_SPEED, 3);
    expect(pace("ControlLeft")).toBeCloseTo(SPRINT_SPEED, 3);
    expect(pace("ShiftLeft")).toBeCloseTo(SNEAK_SPEED, 3);
  });

  it("walks the way it faces", () => {
    const east = walked(
      { ...standing(), yaw: Math.PI / 2 },
      keys("KeyW"),
      floor,
      60,
    );
    expect(east.body.feet[0]).toBeGreaterThan(2);
    expect(east.body.feet[2]).toBeCloseTo(0);
  });

  it("falls faster and faster and lands on the floor", () => {
    const high: Walker = {
      ...standing([0, 6, 0]),
      body: { feet: [0, 6, 0], velocity: [0, 0, 0], onGround: false },
    };
    const first = stepWalk(high, keys(), floor, FRAME);
    const second = stepWalk(first.walker, keys(), floor, FRAME);
    expect(first.moving).toBe(true);
    expect(second.walker.body.velocity[1]).toBeLessThan(
      first.walker.body.velocity[1],
    );
    const down = walked(high, keys(), floor, 120);
    expect(down.body.feet[1]).toBeCloseTo(0, 5);
    expect(down.body.onGround).toBe(true);
    expect(down.body.velocity[1]).toBe(0);
  });

  it("never falls faster than its terminal speed", () => {
    const falling: Walker = {
      ...standing([0, 500, 0]),
      body: { feet: [0, 500, 0], velocity: [0, -59.9, 0], onGround: false },
    };
    const step = stepWalk(falling, keys(), nothing, FRAME);
    expect(step.walker.body.velocity[1]).toBe(-MAX_FALL_SPEED);
  });

  it("jumps from the ground only", () => {
    const grounded = walked(standing(), keys(), floor, 5);
    const jump = stepWalk(grounded, keys("Space"), floor, FRAME);
    expect(jump.walker.body.velocity[1]).toBeGreaterThan(JUMP_SPEED - 1);
    expect(jump.walker.body.feet[1]).toBeGreaterThan(0);
    expect(jump.walker.body.onGround).toBe(false);
    const again = stepWalk(jump.walker, keys("Space"), floor, FRAME);
    expect(again.walker.body.velocity[1]).toBeLessThan(
      jump.walker.body.velocity[1],
    );
  });

  it("stops at a wall and keeps sliding along it", () => {
    const solids: Solids = () => [FLOOR, WALL];
    const walker = walked(standing(), keys("KeyW", "KeyD"), solids, 180);
    expect(walker.body.feet[2]).toBeCloseTo(-2 + 0.3, 5);
    expect(walker.body.velocity[2]).toBe(0);
    expect(walker.body.feet[0]).toBeGreaterThan(3);
  });

  it("turns in the air more slowly than on the ground", () => {
    const airborne: Walker = {
      ...standing([0, 50, 0]),
      body: { feet: [0, 50, 0], velocity: [0, 0, 0], onGround: false },
    };
    const inAir = stepWalk(airborne, keys("KeyW"), nothing, FRAME);
    const onGround = stepWalk(standing(), keys("KeyW"), floor, FRAME);
    expect(-inAir.walker.body.velocity[2]).toBeLessThan(
      -onGround.walker.body.velocity[2],
    );
  });
});

describe("turnedOrbit", () => {
  it("turns with the drag and stops at the top and the bottom", () => {
    const turned = turnedOrbit(ORBIT, 30, -10);
    expect(turned.yaw).toBeCloseTo(1.05);
    expect(turned.pitch).toBeCloseTo(0.4);
    expect(turned.distance).toBe(20);
    expect(turnedOrbit(ORBIT, 0, 5000).pitch).toBe(MAX_PITCH);
    expect(turnedOrbit(ORBIT, 0, -5000).pitch).toBe(-MAX_PITCH);
  });
});

describe("glideOfDrag", () => {
  it("takes four tenths of the newest move and keeps six of what it had", () => {
    const glide = glideOfDrag({ yaw: 1, pitch: -2 }, 10, 20, 0.01);
    expect(glide.yaw).toBeCloseTo(0.6 * 1 + (0.4 * 0.1) / 0.01);
    expect(glide.pitch).toBeCloseTo(0.6 * -2 + (0.4 * 0.2) / 0.01);
  });

  it("keeps what it had for two moves in the same instant", () => {
    const before = { yaw: 1, pitch: -2 };
    expect(glideOfDrag(before, 10, 20, 0)).toBe(before);
  });
});

describe("glideOnRelease", () => {
  it("lets go at the speed of the hand, no faster than its limit", () => {
    expect(glideOnRelease({ yaw: 2, pitch: -1 }, 10)).toEqual({
      yaw: 2,
      pitch: -1,
    });
    expect(glideOnRelease({ yaw: 40, pitch: -40 }, 10)).toEqual({
      yaw: MAX_GLIDE,
      pitch: -MAX_GLIDE,
    });
  });

  it("does not glide when the hand rested before letting go", () => {
    const glide = { yaw: 2, pitch: -1 };
    expect(glideOnRelease(glide, HELD_STILL_MS + 1)).toEqual(NO_GLIDE);
    expect(glideOnRelease(glide, HELD_STILL_MS)).toEqual(glide);
  });
});

describe("lookedAround", () => {
  it("turns the head with the mouse and stops short of straight up", () => {
    const looked = lookedAround(FLIGHT, 100, 50);
    expect(looked.yaw).toBeCloseTo(0.22);
    expect(looked.pitch).toBeCloseTo(0.11);
    expect(looked.position).toEqual(FLIGHT.position);
    expect(lookedAround(FLIGHT, 0, 100000).pitch).toBe(MAX_LOOK);
    expect(lookedAround(FLIGHT, 0, -100000).pitch).toBe(-MAX_LOOK);
  });
});

describe("zoomedBy", () => {
  it("zooms out with the wheel down and in with it up", () => {
    expect(zoomedBy(20, 100, 20)).toBeGreaterThan(20);
    expect(zoomedBy(20, -100, 20)).toBeLessThan(20);
  });

  it("stays between its nearest and a few times the fitted distance", () => {
    expect(zoomedBy(20, -100000, 20)).toBe(MIN_DISTANCE);
    expect(zoomedBy(20, 100000, 20)).toBe(20 * MAX_ZOOM_OUT);
    expect(zoomedBy(20, 100000, 50)).toBe(50 * MAX_ZOOM_OUT);
  });
});

describe("pacedBy", () => {
  it("flies faster with the wheel up and slower with it down", () => {
    expect(pacedBy(1, -100)).toBeGreaterThan(1);
    expect(pacedBy(1, 100)).toBeLessThan(1);
  });

  it("stays between its slowest and its fastest", () => {
    expect(pacedBy(1, 100000)).toBe(MIN_PACE);
    expect(pacedBy(1, -100000)).toBe(MAX_PACE);
  });
});

describe("landed", () => {
  it("puts the feet under the eye and keeps where it looked", () => {
    const walker = landed([3, 10, 4], { yaw: 1, pitch: 0.2 }, nothing, 20);
    expect(walker.yaw).toBe(1);
    expect(walker.pitch).toBe(0.2);
    expect(walker.body.feet).toEqual([3, 10 - EYE_HEIGHT, 4]);
    expect(walker.body.onGround).toBe(false);
    expect(eyeOf(walker)).toEqual([3, 10, 4]);
  });

  it("lifts the feet out of a block they would start inside", () => {
    const block: Box = { min: [0, 0, 0], max: [1, 3, 1] };
    const walker = landed(
      [0.5, 1 + EYE_HEIGHT, 0.5],
      { yaw: 0, pitch: 0 },
      () => [block],
      20,
    );
    expect(walker.body.feet).toEqual([0.5, 3, 0.5]);
  });
});

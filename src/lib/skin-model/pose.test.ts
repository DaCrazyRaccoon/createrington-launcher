import { describe, expect, it } from "vitest";
import { partsOf, type Vector } from "./parts";
import {
  aimUnder,
  AT_REST,
  dotOf,
  framingOf,
  FRONT,
  handOf,
  isAtRest,
  isFramed,
  lookOf,
  nearerTo,
  placedOf,
  rayThrough,
  scaled,
  spotOf,
  standingFit,
  swingTo,
  taken,
  turnedBy,
  turnFromFront,
  unitOf,
  UPRIGHT,
  zoomedAbout,
  type Camera,
} from "./pose";

const PARTS = partsOf("classic");
const EVERY = new Set([0, 1, 2, 3, 4, 5]);
const CAMERA: Camera = {
  yaw: 0.7,
  pitch: -0.3,
  zoom: 1.6,
  pan: [0.2, -0.1],
  centre: [0, 16, 0],
  fit: 0.047,
};
const FROM_THE_FRONT: Camera = {
  ...CAMERA,
  yaw: 0,
  pitch: 0,
  zoom: 1,
  pan: [0, 0],
};

function near(one: readonly number[], other: readonly number[]) {
  expect(one).toHaveLength(other.length);
  one.forEach((value, index) => expect(value).toBeCloseTo(other[index], 6));
}

describe("lookOf and swingTo", () => {
  it("leave everything in place without a turn", () => {
    near(lookOf(0, 0), UPRIGHT);
    near(swingTo(AT_REST), UPRIGHT);
  });

  it("swing a hanging limb to where it is aimed", () => {
    const aims: Vector[] = [
      [1, 0, 0],
      [0, 0, 1],
      [0, 1, 0],
      unitOf([0.3, -0.5, 0.8]),
    ];
    for (const aim of aims) near(turnedBy(swingTo(aim), AT_REST), aim);
  });
});

describe("rayThrough and spotOf", () => {
  it("send a ray through the point a spot shows", () => {
    const point: Vector = [3, 20, -2];
    const ray = rayThrough(CAMERA, 1.3, spotOf(CAMERA, 1.3, point));
    const to = taken(point, ray.from);
    const along = unitOf(ray.along);
    near(to, scaled(along, dotOf(to, along)));
  });
});

describe("framingOf", () => {
  it("frames the standing player as the page shows it", () => {
    const { centre, fit } = framingOf(PARTS, EVERY, 0, 1);
    near(centre, [0, 16, 0]);
    expect(fit).toBeCloseTo(standingFit(1), 2);
  });

  it("moves to a part that is shown alone and comes closer", () => {
    const head = framingOf(PARTS, new Set([0]), 0, 1);
    near(head.centre, [0, 28, 0]);
    expect(head.fit).toBeGreaterThan(framingOf(PARTS, EVERY, 0, 1).fit);
  });

  it("steps back when the player is taken apart", () => {
    expect(framingOf(PARTS, EVERY, 1, 1).fit).toBeLessThan(
      framingOf(PARTS, EVERY, 0, 1).fit,
    );
  });

  it("is limited by the width in a narrow view", () => {
    expect(framingOf(PARTS, EVERY, 0, 0.3).fit).toBeLessThan(
      framingOf(PARTS, EVERY, 0, 1).fit,
    );
  });

  it("frames the standing player when nothing is shown", () => {
    near(framingOf(PARTS, new Set(), 0, 1).centre, [0, 16, 0]);
  });
});

describe("placedOf and handOf", () => {
  it("moves a part by its share when the player is taken apart", () => {
    near(placedOf(PARTS[0], null, 1).shift, [0, 5, 0]);
    near(placedOf(PARTS[0], null, 0.5).shift, [0, 2.5, 0]);
    near(placedOf(PARTS[1], null, 1).shift, [0, 0, 0]);
  });

  it("never turns the head or the body", () => {
    near(placedOf(PARTS[0], [1, 0, 0], 0).turn, UPRIGHT);
    expect(handOf(PARTS[1], null, 0)).toBeNull();
  });

  it("puts the handle past the end of a limb, wherever it points", () => {
    near(handOf(PARTS[2], null, 0) ?? [], [-6, 10.5, 0]);
    near(handOf(PARTS[2], [-1, 0, 0], 0) ?? [], [-17.5, 22, 0]);
    near(handOf(PARTS[2], null, 1) ?? [], [-11, 10.5, 0]);
  });
});

describe("aimUnder", () => {
  function aimAt(spot: [number, number]): Vector {
    return aimUnder(PARTS[3], 0, rayThrough(FROM_THE_FRONT, 1, spot), AT_REST);
  }

  it("leaves a limb at rest when the pointer is on its handle", () => {
    const hand = handOf(PARTS[3], null, 0) ?? AT_REST;
    expect(isAtRest(aimAt(spotOf(FROM_THE_FRONT, 1, hand)))).toBe(true);
  });

  it("points a limb at the pointer", () => {
    const aim = aimAt(spotOf(FROM_THE_FRONT, 1, [17.5, 22, 0]));
    expect(aim[0]).toBeGreaterThan(0.85);
    expect(isAtRest(aim)).toBe(false);
  });

  it("still points a limb when the pointer is further than it reaches", () => {
    const aim = aimAt([0.99, 0.4]);
    expect(aim[0]).toBeGreaterThan(0.9);
    expect(Math.hypot(...aim)).toBeCloseTo(1, 6);
  });

  it("never aims a part that does not turn", () => {
    const ray = rayThrough(FROM_THE_FRONT, 1, [0.5, 0.5]);
    expect(aimUnder(PARTS[0], 0, ray, AT_REST)).toBe(AT_REST);
  });

  it("stays on the side of the joint the limb is on", () => {
    const spot = spotOf(FROM_THE_FRONT, 1, [10, 14, 0]);
    const ray = rayThrough(FROM_THE_FRONT, 1, spot);
    expect(aimUnder(PARTS[3], 0, ray, [0, 0, 1])[2]).toBeGreaterThan(0);
    expect(aimUnder(PARTS[3], 0, ray, [0, 0, -1])[2]).toBeLessThan(0);
  });
});

describe("nearerTo", () => {
  it("arrives at what is wanted", () => {
    let aim: Vector = [1, 0, 0];
    for (let step = 0; step < 60; step++) aim = nearerTo(aim, AT_REST, 0.3);
    expect(aim).toBe(AT_REST);
  });
});

describe("zoomedAbout", () => {
  it("keeps what is under the pointer under the pointer", () => {
    const point: Vector = [2, 26, 3];
    const about = spotOf(CAMERA, 1.2, point);
    near(spotOf(zoomedAbout(CAMERA, 1.7, about), 1.2, point), about);
  });

  it("is centred again once it is zoomed out", () => {
    const out = zoomedAbout(CAMERA, 0.5, [0.4, 0.4]);
    expect(out.zoom).toBeCloseTo(0.8, 6);
    near(out.pan, [0, 0]);
    expect(isFramed({ ...out, zoom: 1 })).toBe(true);
    expect(isFramed(CAMERA)).toBe(false);
  });

  it("stops at its closest and its furthest", () => {
    expect(zoomedAbout(CAMERA, 100, [0, 0]).zoom).toBe(8);
    expect(zoomedAbout(CAMERA, 0.001, [0, 0]).zoom).toBe(0.5);
  });
});

describe("turnFromFront", () => {
  it("is nothing at the front, also after whole turns", () => {
    near(turnFromFront(FRONT.yaw, FRONT.pitch), [0, 0]);
    near(turnFromFront(FRONT.yaw + Math.PI * 4, FRONT.pitch), [0, 0]);
  });

  it("takes the short way back", () => {
    expect(turnFromFront(FRONT.yaw + 5, FRONT.pitch)[0]).toBeCloseTo(
      5 - Math.PI * 2,
      6,
    );
    expect(turnFromFront(FRONT.yaw, 0.5)[1]).toBeCloseTo(0.38, 6);
  });
});

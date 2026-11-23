import {
  noCull,
  rotate,
  scale,
  type Kind,
  type QuadTransform,
} from "./context";
import {
  aabb,
  add,
  assembly,
  CENTER,
  cull,
  NORMALS,
  OPPOSITE,
  scaled,
  UNIT,
  vec3,
  type Face,
} from "./geometry";
import type { Vec3 } from "../vectors";

export const headstock: Kind = (props, _, c) => {
  const facing = (props.facing ?? "north") as Face;
  const normal = NORMALS[facing];
  const upsideDown = props.upside_down === "true";
  for (const top of [true, false]) {
    for (const front of [true, false]) {
      let move: Vec3 = front ? [0, 0, 0] : scaled(normal, -13 / 16);
      const contract = 16 - (front ? 1 : 2);
      let crop = UNIT().contract(
        (normal[0] * contract) / 16,
        10 / 16,
        (normal[2] * contract) / 16,
      );
      if (!front) crop = crop.shift(...scaled(normal, 14 / 16));
      if (top) crop = crop.shift(0, 10 / 16, 0);
      else move = add(move, [0, 4 / 16, 0]);
      if (upsideDown) move = add(move, [0, -4 / 16, 0]);
      c.raw(
        crop,
        move,
        (face) =>
          (front && face === facing) ||
          (!front && face === OPPOSITE[facing]) ||
          (top && face === "down") ||
          (!top && face === "up"),
      );
    }
  }
};

export const beam: Kind = (props, _, c) => {
  const axis = props.axis ?? "y";
  const t = assembly()
    .rotateX(axis === "y" ? 90 : 0)
    .rotateY(axis === "x" ? 90 : 0);
  c.piece(t, vec3(4, 4, 0), aabb(4, 4, 16), cull("up", "east"));
  c.piece(t, vec3(8, 4, 0), aabb(4, 4, 16).move(12, 0, 0), cull("up", "west"));
  c.piece(
    t,
    vec3(4, 8, 0),
    aabb(4, 4, 16).move(0, 12, 0),
    cull("down", "east"),
  );
  c.piece(
    t,
    vec3(8, 8, 0),
    aabb(4, 4, 16).move(12, 12, 0),
    cull("down", "west"),
  );
};

export const shaft: Kind = (props, _, c) => {
  const axis = props.axis ?? "y";
  const t = assembly()
    .rotateY(axis === "x" ? 90 : 0)
    .rotateX(axis === "y" ? 90 : 0);
  c.piece(t, vec3(6, 6, 0), aabb(2, 2, 16), cull("up", "east"), noCull);
  c.piece(
    t,
    vec3(8, 6, 0),
    aabb(2, 2, 16).move(14, 0, 0),
    cull("up", "west"),
    noCull,
  );
  c.piece(
    t,
    vec3(6, 8, 0),
    aabb(2, 2, 16).move(0, 14, 0),
    cull("down", "east"),
    noCull,
  );
  c.piece(
    t,
    vec3(8, 8, 0),
    aabb(2, 2, 16).move(14, 14, 0),
    cull("down", "west"),
    noCull,
  );
};

export const cogwheel: Kind = (props, part, c) => {
  if (part === "shaft") {
    shaft(props, part, c);
    return;
  }
  const axis = props.axis ?? "y";
  for (let i = 0; i < 4; i++) {
    const t = assembly()
      .rotateZ(i * 90)
      .rotateY(axis === "x" ? 90 : 0)
      .rotateX(axis === "y" ? 90 : 0);
    c.piece(
      t,
      vec3(4, 4, 6),
      aabb(4, 4, 2),
      cull("east", "south", "up"),
      noCull,
    );
    c.piece(
      t,
      vec3(4, 4, 8),
      aabb(4, 4, 2).move(0, 0, 14),
      cull("east", "north", "up"),
      noCull,
    );
    c.piece(
      t,
      vec3(2, 2, 6.55),
      aabb(6, 6, 1.45),
      cull("east", "south", "up"),
      noCull,
    );
    c.piece(
      t,
      vec3(2, 2, 8),
      aabb(6, 6, 1.45).move(0, 0, 14.55),
      cull("east", "north", "up"),
      noCull,
    );
    for (let j = 0; j < 2; j++) {
      const tooth: QuadTransform[] = [
        scale(CENTER, [1, 18 / 16, 1 + j * 0.02]),
        rotate(CENTER, [0, 0, j * 45]),
        noCull,
      ];
      c.piece(
        t,
        vec3(6.5, 0, 6.5),
        aabb(1.5, 16, 1.5),
        cull("east", "south"),
        ...tooth,
      );
      c.piece(
        t,
        vec3(6.5, 0, 8),
        aabb(1.5, 16, 1.5).move(0, 0, 14.5),
        cull("east", "north"),
        ...tooth,
      );
    }
  }
};

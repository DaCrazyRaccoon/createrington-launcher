import type { Kind } from "./context";
import {
  aabb,
  add,
  assembly,
  CLOCKWISE,
  COUNTERCLOCKWISE,
  cull,
  FACES,
  HORIZONTAL,
  int,
  NORMALS,
  OPPOSITE,
  scaled,
  UNIT,
  vec3,
  yRot,
  type Face,
} from "./geometry";
import type { Vec3 } from "../vectors";

export const verticalStep: Kind = (props, _, c) => {
  const t = assembly().rotateY(yRot(props.facing));
  c.piece(t, vec3(8, 0, 8), aabb(4, 16, 4), cull("east", "south"));
  c.piece(
    t,
    vec3(12, 0, 8),
    aabb(4, 16, 4).move(12, 0, 0),
    cull("west", "south"),
  );
  c.piece(
    t,
    vec3(8, 0, 12),
    aabb(4, 16, 4).move(0, 0, 12),
    cull("east", "north"),
  );
  c.piece(
    t,
    vec3(12, 0, 12),
    aabb(4, 16, 4).move(12, 0, 12),
    cull("west", "north"),
  );
};

export const pressurePlate: Kind = (props, _, c) => {
  const powered = props.powered === "true" || int(props.power, 0) > 0;
  const height = powered ? 0.5 : 1;
  const t = assembly();
  c.piece(t, vec3(1, 0, 1), aabb(7, height, 7), cull("south", "east"));
  c.piece(
    t,
    vec3(8, 0, 8),
    aabb(7, height, 7).move(9, 0, 9),
    cull("north", "west"),
  );
  c.piece(
    t,
    vec3(8, 0, 1),
    aabb(7, height, 7).move(9, 0, 0),
    cull("west", "south"),
  );
  c.piece(
    t,
    vec3(1, 0, 8),
    aabb(7, height, 7).move(0, 0, 9),
    cull("north", "east"),
  );
};

export const board: Kind = (props, part, c) => {
  if (!FACES.includes(part as Face) || props[part] !== "true") return;
  const side = part as Face;
  const on = (face: Face) => props[face] === "true";
  if (side === "up" || side === "down") {
    const culled = HORIZONTAL.filter(on);
    c.piece(
      assembly().flipY(side === "up"),
      vec3(0, 0, 0),
      aabb(16, 1, 16),
      cull(...culled),
    );
    return;
  }
  const culled: Face[] = [];
  if (on("up")) culled.push("up");
  if (on("down")) culled.push("down");
  if (on(CLOCKWISE[side])) culled.push("east");
  if (on(COUNTERCLOCKWISE[side])) culled.push("west");
  c.piece(
    assembly().rotateY(yRot(side) + 180),
    vec3(0, 0, 0),
    aabb(16, 16, 1),
    cull(...culled),
  );
};

export const panel: Kind = (props, _, c) => {
  const facing = (props.facing ?? "up") as Face;
  const normal = NORMALS[facing] ?? NORMALS.up;
  for (const front of [true, false]) {
    const contract = 16 - (front ? 1 : 2);
    let crop = UNIT().contract(...scaled(normal, contract / 16));
    if (!front) crop = crop.shift(...scaled(normal, 14 / 16));
    const move = scaled(normal, front ? 0 : -13 / 16);
    const skipped = front ? facing : OPPOSITE[facing];
    c.raw(crop, move, (face) => face === skipped);
  }
};

export const step: Kind = (props, _, c) => {
  const facing = (props.facing ?? "south") as Face;
  const normal = NORMALS[facing] ?? NORMALS.south;
  const upper = props.half === "top";
  const base = UNIT().contract(-normal[0] * 0.75, 0.75, -normal[2] * 0.75);
  for (const top of [true, false]) {
    for (const front of [true, false]) {
      let crop = base;
      if (front) crop = crop.shift(...scaled(normal, -0.75));
      if (top) crop = crop.shift(0, 0.75, 0);
      let move: Vec3 = [0, 0, 0];
      if (front) move = add(move, scaled(normal, 0.5));
      if (top !== upper) move = add(move, [0, upper ? 0.5 : -0.5, 0]);
      c.raw(
        crop,
        move,
        (face) =>
          (front && face === facing) ||
          (!front && face === OPPOSITE[facing]) ||
          (!top && face === "up") ||
          (top && face === "down"),
      );
    }
  }
};

import type { Kind } from "./context";
import {
  aabb,
  assembly,
  CLOCKWISE,
  cull,
  HORIZONTAL,
  OPPOSITE,
  vec3,
  yRot,
  type Face,
} from "./geometry";

export const wall: Kind = (props, _, c) => {
  const sides = Object.fromEntries(
    HORIZONTAL.map((side) => [side, props[side] ?? "none"]),
  ) as Record<Face, string>;
  const tall = HORIZONTAL.some((side) => sides[side] === "tall");
  if (props.up === "true") {
    for (const side of HORIZONTAL) {
      c.piece(
        assembly().rotateY(yRot(side)),
        vec3(4, 0, 4),
        aabb(4, 16, 4),
        cull("south", "east"),
      );
    }
    for (const side of HORIZONTAL) {
      const t = assembly().rotateY(yRot(side));
      if (sides[side] === "low") {
        c.piece(t, vec3(5, 0, 12), aabb(3, 7, 4), cull("up", "north", "east"));
        c.piece(
          t,
          vec3(8, 0, 12),
          aabb(3, 7, 4).move(13, 0, 0),
          cull("up", "north", "west"),
        );
        c.piece(
          t,
          vec3(5, 7, 12),
          aabb(3, 7, 4).move(0, 9, 0),
          cull("down", "north", "east"),
        );
        c.piece(
          t,
          vec3(8, 7, 12),
          aabb(3, 7, 4).move(13, 9, 0),
          cull("down", "north", "west"),
        );
      } else if (sides[side] === "tall") {
        c.piece(t, vec3(5, 0, 12), aabb(3, 16, 4), cull("north", "east"));
        c.piece(
          t,
          vec3(8, 0, 12),
          aabb(3, 16, 4).move(13, 0, 0),
          cull("north", "west"),
        );
      }
    }
    return;
  }
  const straight =
    sides.south === sides.north &&
    sides.east === sides.west &&
    (sides.north === "none" || sides.east === "none") &&
    (sides.north !== "none" || sides.east !== "none");
  if (straight) {
    const t = assembly().rotateY(sides.south === "none" ? 90 : 0);
    if (!tall) {
      c.piece(t, vec3(5, 0, 0), aabb(3, 7, 16), cull("up", "east"));
      c.piece(
        t,
        vec3(8, 0, 0),
        aabb(3, 7, 16).move(13, 0, 0),
        cull("up", "west"),
      );
      c.piece(
        t,
        vec3(5, 7, 0),
        aabb(3, 7, 16).move(0, 9, 0),
        cull("down", "east"),
      );
      c.piece(
        t,
        vec3(8, 7, 0),
        aabb(3, 7, 16).move(13, 9, 0),
        cull("down", "west"),
      );
    } else {
      c.piece(t, vec3(5, 0, 0), aabb(3, 16, 16), cull("east"));
      c.piece(t, vec3(8, 0, 0), aabb(3, 16, 16).move(13, 0, 0), cull("west"));
    }
    return;
  }
  const present = HORIZONTAL.filter((side) => sides[side] !== "none");
  let extendSide: Face | null = null;
  if (present.length === 1) {
    extendSide = present[0];
  } else {
    for (const side of HORIZONTAL) {
      const t = assembly().rotateY(yRot(side));
      const opposite = sides[OPPOSITE[side]];
      const adjacent = sides[CLOCKWISE[side]];
      if (tall) {
        const more: Face[] = [];
        if (opposite === "tall") more.push("north");
        if (adjacent === "tall") more.push("west");
        c.piece(
          t,
          vec3(5, 0, 5),
          aabb(3, 16, 3),
          cull("south", "east", ...more),
        );
      } else {
        const more: Face[] = [];
        if (opposite !== "none") more.push("north");
        if (adjacent !== "none") more.push("west");
        c.piece(
          t,
          vec3(5, 0, 5),
          aabb(3, 7, 3),
          cull("up", "south", "east", ...more),
        );
        c.piece(
          t,
          vec3(5, 7, 5),
          aabb(3, 7, 3).move(0, 9, 0),
          cull("down", "south", "east", ...more),
        );
      }
    }
  }
  for (const side of HORIZONTAL) {
    if (sides[side] === "none") continue;
    const t = assembly().rotateY(yRot(side));
    const extend = extendSide === side;
    const end: Face[] = extend ? [] : ["north"];
    const at = extend ? 5 : 11;
    const length = extend ? 11 : 5;
    if (sides[side] === "low") {
      c.piece(
        t,
        vec3(5, 0, at),
        aabb(3, 7, length),
        cull("up", "east", ...end),
      );
      c.piece(
        t,
        vec3(8, 0, at),
        aabb(3, 7, length).move(13, 0, 0),
        cull("up", "west", ...end),
      );
      c.piece(
        t,
        vec3(5, 7, at),
        aabb(3, 7, length).move(0, 9, 0),
        cull("down", "east", ...end),
      );
      c.piece(
        t,
        vec3(8, 7, at),
        aabb(3, 7, length).move(13, 9, 0),
        cull("down", "west", ...end),
      );
    } else {
      c.piece(t, vec3(5, 0, at), aabb(3, 16, length), cull("east", ...end));
      c.piece(
        t,
        vec3(8, 0, at),
        aabb(3, 16, length).move(13, 0, 0),
        cull("west", ...end),
      );
    }
  }
};

import type { Kind } from "./context";
import { aabb, assembly, cull, vec3, yRot, type Face } from "./geometry";

export const trapdoor: Kind = (props, _, c) => {
  const t = assembly()
    .rotateY(yRot(props.facing))
    .flipY(props.half === "top");
  if (props.open !== "true") {
    c.piece(t, vec3(0, 0, 0), aabb(16, 1, 16), cull("up"));
    c.piece(t, vec3(0, 1, 0), aabb(16, 2, 16).move(0, 14, 0), cull("down"));
  } else {
    c.piece(t, vec3(0, 0, 0), aabb(16, 16, 1), cull("south"));
    c.piece(t, vec3(0, 0, 1), aabb(16, 16, 2).move(0, 0, 14), cull("north"));
  }
};

export const fenceGate: Kind = (props, _, c) => {
  const wallOffset = props.in_wall === "true" ? -3 : 0;
  const rot = yRot(props.facing);
  const t = assembly().rotateY(rot);
  for (const eastSide of [false, true]) {
    const x = eastSide ? 14 : 0;
    c.piece(
      t,
      vec3(x, 5 + wallOffset, 7),
      aabb(1, 6, 1),
      cull("up", "south", "east"),
    );
    c.piece(
      t,
      vec3(x + 1, 5 + wallOffset, 7),
      aabb(1, 6, 1).move(15, 0, 0),
      cull("up", "south", "west"),
    );
    c.piece(
      t,
      vec3(x, 5 + wallOffset, 8),
      aabb(1, 6, 1).move(0, 0, 15),
      cull("up", "north", "east"),
    );
    c.piece(
      t,
      vec3(x + 1, 5 + wallOffset, 8),
      aabb(1, 6, 1).move(15, 0, 15),
      cull("up", "north", "west"),
    );
    c.piece(
      t,
      vec3(x, 11 + wallOffset, 7),
      aabb(1, 5, 1).move(0, 11, 0),
      cull("down", "south", "east"),
    );
    c.piece(
      t,
      vec3(x + 1, 11 + wallOffset, 7),
      aabb(1, 5, 1).move(15, 11, 0),
      cull("down", "south", "west"),
    );
    c.piece(
      t,
      vec3(x, 11 + wallOffset, 8),
      aabb(1, 5, 1).move(0, 11, 15),
      cull("down", "north", "east"),
    );
    c.piece(
      t,
      vec3(x + 1, 11 + wallOffset, 8),
      aabb(1, 5, 1).move(15, 11, 15),
      cull("down", "north", "west"),
    );
  }
  if (props.open === "true") {
    for (const eastDoor of [false, true]) {
      for (const eastSide of [false, true]) {
        const x = (eastDoor ? 14 : 0) + (eastSide ? 1 : 0);
        const far = eastSide ? 15 : 0;
        const inner: Face = eastSide ? "west" : "east";
        c.piece(
          t,
          vec3(x, 12 + wallOffset, 9),
          aabb(1, 3, 6).move(far, 13, 10),
          cull("north", inner),
        );
        c.piece(
          t,
          vec3(x, 9 + wallOffset, 13),
          aabb(1, 3, 2).move(far, 7, 14),
          cull("up", "down", inner),
        );
        c.piece(
          t,
          vec3(x, 6 + wallOffset, 9),
          aabb(1, 3, 6).move(far, 0, 10),
          cull("north", inner),
        );
      }
    }
    return;
  }
  for (const southSide of [false, true]) {
    const t2 = assembly().rotateY(rot + (southSide ? 180 : 0));
    c.piece(
      t2,
      vec3(8, 12 + wallOffset, 7),
      aabb(6, 3, 1).move(0, 13, 0),
      cull("south", "east", "west"),
    );
    c.piece(
      t2,
      vec3(8, 9 + wallOffset, 7),
      aabb(2, 3, 1).move(0, 7, 0),
      cull("up", "down", "south", "west"),
    );
    c.piece(
      t2,
      vec3(8, 6 + wallOffset, 7),
      aabb(6, 3, 1),
      cull("south", "east", "west"),
    );
    c.piece(
      t2,
      vec3(2, 12 + wallOffset, 7),
      aabb(6, 3, 1).move(10, 13, 0),
      cull("south", "east", "west"),
    );
    c.piece(
      t2,
      vec3(6, 9 + wallOffset, 7),
      aabb(2, 3, 1).move(14, 7, 0),
      cull("up", "down", "south", "east"),
    );
    c.piece(
      t2,
      vec3(2, 6 + wallOffset, 7),
      aabb(6, 3, 1).move(10, 0, 0),
      cull("south", "east", "west"),
    );
  }
};

export const slidingDoor: Kind = (props, _, c) => {
  if (props.visible === "false") return;
  const t = assembly().rotateY(yRot(props.facing));
  const lower = props.half !== "upper";
  if (props.ct === "true") {
    if (lower) {
      c.piece(t, vec3(0, 0, 0), aabb(16, 12, 2), cull("south", "up"));
      c.piece(
        t,
        vec3(0, 12, 0),
        aabb(16, 4, 2).move(0, 4, 0),
        cull("south", "down"),
      );
      c.piece(
        t,
        vec3(0, 0, 2),
        aabb(16, 12, 1).move(0, 0, 15),
        cull("north", "up"),
      );
      c.piece(
        t,
        vec3(0, 12, 2),
        aabb(16, 4, 1).move(0, 4, 15),
        cull("north", "down"),
      );
    } else {
      c.piece(
        t,
        vec3(0, 4, 0),
        aabb(16, 12, 2).move(0, 4, 0),
        cull("south", "down"),
      );
      c.piece(
        t,
        vec3(0, 0, 0),
        aabb(16, 4, 2).move(0, 8, 0),
        cull("south", "up"),
      );
      c.piece(
        t,
        vec3(0, 4, 2),
        aabb(16, 12, 1).move(0, 4, 15),
        cull("north", "down"),
      );
      c.piece(
        t,
        vec3(0, 0, 2),
        aabb(16, 4, 1).move(0, 8, 15),
        cull("north", "up"),
      );
    }
    return;
  }
  c.piece(t, vec3(0, 0, 0), aabb(16, 16, 2), cull("south"));
  c.piece(t, vec3(0, 0, 2), aabb(16, 16, 1).move(0, 0, 15), cull("north"));
};

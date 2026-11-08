import type { Context, Kind } from "./context";
import { aabb, assembly, cull, vec3, yRot, type Assembly } from "./geometry";

function straightStairs(c: Context, t: Assembly) {
  c.piece(t, vec3(0, 0, 0), aabb(16, 4, 8), cull("up", "south"));
  c.piece(
    t,
    vec3(0, 4, 0),
    aabb(16, 4, 8).move(0, 12, 0),
    cull("down", "south"),
  );
  c.piece(t, vec3(0, 0, 8), aabb(16, 8, 8).move(0, 0, 8), cull("up", "north"));
  c.piece(
    t,
    vec3(0, 8, 8),
    aabb(16, 8, 4).move(0, 8, 0),
    cull("down", "south"),
  );
  c.piece(
    t,
    vec3(0, 8, 12),
    aabb(16, 8, 4).move(0, 8, 12),
    cull("down", "north"),
  );
}

function innerStairs(c: Context, t: Assembly) {
  c.piece(t, vec3(0, 0, 0), aabb(8, 4, 8), cull("up", "south", "east"));
  c.piece(
    t,
    vec3(0, 4, 0),
    aabb(8, 4, 8).move(0, 12, 0),
    cull("down", "south", "east"),
  );
  c.piece(t, vec3(0, 0, 8), aabb(16, 8, 8).move(0, 0, 8), cull("up", "north"));
  c.piece(
    t,
    vec3(8, 8, 8),
    aabb(8, 8, 8).move(8, 8, 8),
    cull("down", "north", "west"),
  );
  c.piece(
    t,
    vec3(0, 8, 12),
    aabb(8, 8, 4).move(0, 8, 12),
    cull("down", "north", "east"),
  );
  c.piece(
    t,
    vec3(0, 8, 8),
    aabb(8, 8, 4).move(0, 8, 0),
    cull("down", "south", "east"),
  );
  c.piece(
    t,
    vec3(12, 8, 0),
    aabb(4, 8, 8).move(12, 8, 0),
    cull("down", "south", "west"),
  );
  c.piece(
    t,
    vec3(8, 8, 0),
    aabb(4, 8, 8).move(0, 8, 0),
    cull("down", "south", "east"),
  );
  c.piece(
    t,
    vec3(8, 0, 0),
    aabb(8, 8, 8).move(8, 0, 0),
    cull("up", "south", "west"),
  );
}

function outerStairs(c: Context, t: Assembly) {
  c.piece(t, vec3(0, 0, 0), aabb(8, 4, 16), cull("up", "east"));
  c.piece(
    t,
    vec3(0, 4, 0),
    aabb(8, 4, 16).move(0, 12, 0),
    cull("down", "east"),
  );
  c.piece(
    t,
    vec3(8, 0, 0),
    aabb(8, 4, 8).move(8, 0, 0),
    cull("up", "south", "west"),
  );
  c.piece(
    t,
    vec3(8, 4, 0),
    aabb(8, 4, 8).move(8, 12, 0),
    cull("down", "south", "west"),
  );
  c.piece(
    t,
    vec3(8, 0, 8),
    aabb(8, 8, 8).move(8, 0, 8),
    cull("up", "north", "west"),
  );
  c.piece(
    t,
    vec3(12, 8, 12),
    aabb(4, 8, 4).move(12, 8, 12),
    cull("down", "north", "west"),
  );
  c.piece(
    t,
    vec3(8, 8, 12),
    aabb(4, 8, 4).move(0, 8, 12),
    cull("down", "north", "east"),
  );
  c.piece(
    t,
    vec3(12, 8, 8),
    aabb(4, 8, 4).move(12, 8, 0),
    cull("down", "south", "west"),
  );
  c.piece(
    t,
    vec3(8, 8, 8),
    aabb(4, 8, 4).move(0, 8, 0),
    cull("down", "south", "east"),
  );
}

export const stairs: Kind = (props, _, c) => {
  const facing = yRot(props.facing);
  const top = props.half === "top";
  const shape = props.shape ?? "straight";
  if (shape === "straight") {
    straightStairs(c, assembly().rotateY(facing).flipY(top));
  } else if (shape === "inner_left" || shape === "inner_right") {
    innerStairs(
      c,
      assembly()
        .flipX(shape === "inner_right")
        .rotateY(facing)
        .flipY(top),
    );
  } else {
    outerStairs(
      c,
      assembly()
        .flipX(shape === "outer_right")
        .rotateY(facing)
        .flipY(top),
    );
  }
};

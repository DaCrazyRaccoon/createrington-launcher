import type { Kind } from "./context";
import { aabb, assembly, cull, int, vec3, yRot } from "./geometry";

export const block: Kind = (_, __, c) => c.all();

export const layer: Kind = (props, _, c) => {
  const layers = int(props.layers, 1);
  const facing = props.facing ?? "up";
  if (facing === "up" || facing === "down") {
    const t = assembly().flipY(facing === "down");
    c.piece(t, vec3(0, 0, 0), aabb(16, layers, 16), cull("up"));
    c.piece(
      t,
      vec3(0, layers, 0),
      aabb(16, layers, 16).move(0, 16 - layers, 0),
      cull("down"),
    );
  } else {
    const t = assembly().rotateY(yRot(facing));
    c.piece(t, vec3(0, 0, 0), aabb(16, 16, layers), cull("south"));
    c.piece(
      t,
      vec3(0, 0, layers),
      aabb(16, 16, layers).move(0, 0, 16 - layers),
      cull("north"),
    );
  }
};

export const slice: Kind = (props, _, c) => {
  const l = int(props.layers, 1);
  const t = assembly()
    .rotateY(yRot(props.facing))
    .flipY(props.half === "top");
  c.piece(
    t,
    vec3(0, 0, 16 - l),
    aabb(16, l, l).move(0, 0, 16 - l),
    cull("up", "north"),
  );
  c.piece(
    t,
    vec3(0, l, 16 - l),
    aabb(16, l, l).move(0, 16 - l, 16 - l),
    cull("down", "north"),
  );
  c.piece(t, vec3(0, 0, 16 - l * 2), aabb(16, l, l), cull("up", "south"));
  c.piece(
    t,
    vec3(0, l, 16 - l * 2),
    aabb(16, l, l).move(0, 16 - l, 0),
    cull("down", "south"),
  );
};

export const verticalSlice: Kind = (props, _, c) => {
  const l = int(props.layers, 1);
  const t = assembly().rotateY(yRot(props.facing));
  c.piece(
    t,
    vec3(16 - l, 0, 16 - l),
    aabb(l, 16, l).move(16 - l, 0, 16 - l),
    cull("west", "north"),
  );
  c.piece(
    t,
    vec3(16 - l, 0, 16 - l * 2),
    aabb(l, 16, l).move(16 - l, 0, 0),
    cull("west", "south"),
  );
  c.piece(
    t,
    vec3(16 - l * 2, 0, 16 - l),
    aabb(l, 16, l).move(0, 0, 16 - l),
    cull("east", "north"),
  );
  c.piece(
    t,
    vec3(16 - l * 2, 0, 16 - l * 2),
    aabb(l, 16, l),
    cull("east", "south"),
  );
};

export const slab: Kind = (props, part, c) => {
  const type = props.type ?? "bottom";
  if (
    (part === "top" && type === "bottom") ||
    (part === "bottom" && type === "top")
  )
    return;
  const axis = props.axis ?? "y";
  const positive = part === "bottom";
  if (axis === "y") {
    const t = assembly().flipY(!positive);
    c.piece(t, vec3(0, 0, 0), aabb(16, 4, 16), cull("up"));
    c.piece(t, vec3(0, 4, 0), aabb(16, 4, 16).move(0, 12, 0), cull("down"));
    return;
  }
  const facing =
    axis === "x" ? (positive ? "east" : "west") : positive ? "south" : "north";
  const t = assembly().rotateY(yRot(facing));
  c.piece(t, vec3(0, 0, 0), aabb(16, 16, 4), cull("south"));
  c.piece(t, vec3(0, 0, 4), aabb(16, 16, 4).move(0, 0, 12), cull("north"));
};

export const halfLayer: Kind = (props, part, c) => {
  if (part !== "positive_layers" && part !== "negative_layers") return;
  const l = int(props[part], 0);
  if (l === 0) return;
  const positive = part === "positive_layers";
  const rot = props.axis === "x" ? 0 : 90;
  const t = assembly()
    .rotateY(rot + (positive ? 180 : 0))
    .flipY(props.half === "top");
  c.piece(t, vec3(0, 0, 0), aabb(4, l, 16), cull("east", "up"));
  c.piece(
    t,
    vec3(0, l, 0),
    aabb(4, l, 16).move(0, 16 - l, 0),
    cull("east", "down"),
  );
  c.piece(t, vec3(4, 0, 0), aabb(4, l, 16).move(12, 0, 0), cull("west", "up"));
  c.piece(
    t,
    vec3(4, l, 0),
    aabb(4, l, 16).move(12, 16 - l, 0),
    cull("west", "down"),
  );
};

export const stackedHalfLayer: Kind = (props, part, c) => {
  if (part !== "positive_layers" && part !== "negative_layers") return;
  const l = int(props[part], 0);
  if (l === 0) return;
  const positive = part === "positive_layers";
  const t = assembly()
    .flipY(positive)
    .rotateY(yRot(props.facing) + 180);
  c.piece(t, vec3(0, 0, 0), aabb(16, 4, l), cull("up", "south"));
  c.piece(
    t,
    vec3(0, 0, l),
    aabb(16, 4, l).move(0, 0, 16 - l),
    cull("up", "north"),
  );
  c.piece(
    t,
    vec3(0, 4, 0),
    aabb(16, 4, l).move(0, 12, 0),
    cull("down", "south"),
  );
  c.piece(
    t,
    vec3(0, 4, l),
    aabb(16, 4, l).move(0, 12, 16 - l),
    cull("down", "north"),
  );
};

export const verticalHalfLayer: Kind = (props, part, c) => {
  if (part !== "positive_layers" && part !== "negative_layers") return;
  const l = int(props[part], 0);
  if (l === 0) return;
  const positive = part === "positive_layers";
  const t = assembly()
    .flipX(!positive)
    .rotateY(yRot(props.facing) + 180);
  c.piece(t, vec3(0, 0, 0), aabb(4, 16, l), cull("east", "south"));
  c.piece(
    t,
    vec3(0, 0, l),
    aabb(4, 16, l).move(0, 0, 16 - l),
    cull("east", "north"),
  );
  c.piece(
    t,
    vec3(4, 0, 0),
    aabb(4, 16, l).move(12, 0, 0),
    cull("west", "south"),
  );
  c.piece(
    t,
    vec3(4, 0, l),
    aabb(4, 16, l).move(12, 0, 16 - l),
    cull("west", "north"),
  );
};

const BYTES = [
  "bottom_northwest",
  "bottom_northeast",
  "bottom_southwest",
  "bottom_southeast",
  "top_northwest",
  "top_northeast",
  "top_southwest",
  "top_southeast",
];

export const byteKind: Kind = (props, part, c) => {
  for (const bite of part === "material" ? BYTES : [part]) {
    if (props[bite] !== "true") continue;
    const x = bite.endsWith("east") ? 8 : 0;
    const y = bite.startsWith("top") ? 8 : 0;
    const z = bite.includes("south") ? 8 : 0;
    for (const dy of [0, 1]) {
      for (const dz of [0, 1]) {
        for (const dx of [0, 1]) {
          c.piece(
            assembly(),
            vec3(x + dx * 4, y + dy * 4, z + dz * 4),
            aabb(4, 4, 4).move(dx * 12, dy * 12, dz * 12),
            cull(
              dy ? "down" : "up",
              dx ? "west" : "east",
              dz ? "north" : "south",
            ),
          );
        }
      }
    }
  }
};

export const cornerSlice: Kind = (props, _, c) => {
  const l = int(props.layers, 1);
  const t = assembly()
    .rotateY(yRot(props.facing))
    .flipY(props.half === "top");
  for (const top of [false, true]) {
    for (const [farX, farZ] of [
      [true, true],
      [false, true],
      [true, false],
      [false, false],
    ]) {
      c.piece(
        t,
        vec3(
          farX ? 16 - l : 16 - 2 * l,
          top ? l : 0,
          farZ ? 16 - l : 16 - 2 * l,
        ),
        aabb(l, l, l).move(
          farX ? 16 - l : 0,
          top ? 16 - l : 0,
          farZ ? 16 - l : 0,
        ),
        cull(
          top ? "down" : "up",
          farX ? "west" : "east",
          farZ ? "north" : "south",
        ),
      );
    }
  }
};

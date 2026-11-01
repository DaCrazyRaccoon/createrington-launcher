import { Identifier } from "deepslate/core";
import { Vector } from "deepslate/math";
import type { NbtCompound } from "deepslate/nbt";
import {
  Cull,
  Mesh,
  Quad,
  SpecialRenderers,
  Vertex,
  type Resources,
} from "deepslate/render";
import type { Material } from "./generated/Material";
import type { PaletteBlock } from "./generated/PaletteBlock";

type Vec3 = [number, number, number];
type Face = "up" | "down" | "north" | "south" | "east" | "west";
type Faces = Record<Face, boolean>;
type Properties = Record<string, string>;

interface Vtx {
  pos: Vec3;
  uv: [number, number];
}

interface Piece {
  v: Vtx[];
  limit: [number, number, number, number];
  color: [number, number, number];
  noCull: boolean;
}

interface Source extends Piece {
  face: Face;
}

type Op = { axis: 0 | 1 | 2; angle: number } | { flip: 0 | 1 | 2 };
type QuadTransform = (piece: Piece) => boolean;
type Kind = (props: Properties, part: string, context: Context) => void;

const EPSILON = 0.02 / 16;
const UV_EPSILON = 1e-6;
const COPYCAT_BASE = "create:block/copycat_base";
const KEEPS_OWN_MODEL = new Set(["railways:copycat_headstock"]);
export const TRANSLUCENT_COPYCAT = "/translucent";
const OPAQUE_COPYCAT = "/copycat";
const AXIS_EPSILON = 0.05;
const CENTER: Vec3 = [0.5, 0.5, 0.5];
const UNIT = () => new Box([0, 0, 0], [1, 1, 1]);
const FACES: Face[] = ["up", "down", "north", "south", "east", "west"];
const NORMALS: Record<Face, Vec3> = {
  up: [0, 1, 0],
  down: [0, -1, 0],
  north: [0, 0, -1],
  south: [0, 0, 1],
  east: [1, 0, 0],
  west: [-1, 0, 0],
};
const Y_ROTATION: Record<string, number> = {
  south: 0,
  west: 90,
  north: 180,
  east: 270,
};
const OPPOSITE: Record<Face, Face> = {
  up: "down",
  down: "up",
  north: "south",
  south: "north",
  east: "west",
  west: "east",
};
const CLOCKWISE: Record<string, Face> = {
  north: "east",
  east: "south",
  south: "west",
  west: "north",
};
const COUNTERCLOCKWISE: Record<string, Face> = {
  north: "west",
  west: "south",
  south: "east",
  east: "north",
};
const HORIZONTAL: Face[] = ["north", "east", "south", "west"];

class Box {
  constructor(
    public min: Vec3,
    public max: Vec3,
  ) {}

  move(dx: number, dy: number, dz: number): Box {
    return this.shift(dx / 16, dy / 16, dz / 16);
  }

  shift(dx: number, dy: number, dz: number): Box {
    const d: Vec3 = [dx, dy, dz];
    return new Box(add(this.min, d), add(this.max, d));
  }

  contract(x: number, y: number, z: number): Box {
    const min: Vec3 = [...this.min];
    const max: Vec3 = [...this.max];
    for (const [axis, amount] of [x, y, z].entries()) {
      if (amount < 0) min[axis] -= amount;
      else if (amount > 0) max[axis] -= amount;
    }
    return new Box(min, max);
  }
}

function vec3(x: number, y: number, z: number): Vec3 {
  return [x / 16, y / 16, z / 16];
}

function aabb(sizeX: number, sizeY: number, sizeZ: number): Box {
  return new Box([0, 0, 0], [sizeX / 16, sizeY / 16, sizeZ / 16]);
}

function cull(...faces: Face[]): Faces {
  const culled = {} as Faces;
  for (const face of FACES) culled[face] = faces.includes(face);
  return culled;
}

function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

function sub(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

function scaled(a: Vec3, by: number): Vec3 {
  return [a[0] * by, a[1] * by, a[2] * by];
}

function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

function int(value: string | undefined, fallback: number): number {
  const parsed = Number.parseInt(value ?? "", 10);
  return Number.isNaN(parsed) ? fallback : parsed;
}

function yRot(facing: string | undefined): number {
  return Y_ROTATION[facing ?? "south"] ?? 0;
}

function map(
  fromStart: number,
  fromEnd: number,
  toStart: number,
  toEnd: number,
  value: number,
): number {
  return (
    toStart + ((value - fromStart) / (fromEnd - fromStart)) * (toEnd - toStart)
  );
}

function faceOf(normal: Vec3): Face {
  const [x, y, z] = normal;
  let axis: 0 | 1 | 2 = 1;
  let longest = Math.abs(y);
  if (Math.abs(x) > longest + AXIS_EPSILON) {
    axis = 0;
    longest = Math.abs(x);
  }
  if (Math.abs(z) > longest + AXIS_EPSILON) axis = 2;
  if (axis === 0) return x > 0 ? "east" : "west";
  if (axis === 1) return y > 0 ? "up" : "down";
  return z > 0 ? "south" : "north";
}

function lightFace(piece: Piece): Face {
  const [a, b, c, d] = piece.v.map((vertex) => vertex.pos);
  return faceOf(cross(sub(c, a), sub(d, b)));
}

function applyOp(op: Op, p: Vec3): Vec3 {
  const [x, y, z] = p;
  if ("flip" in op) {
    const flipped: Vec3 = [x, y, z];
    flipped[op.flip] = 1 - flipped[op.flip];
    return flipped;
  }
  const angle = ((op.angle % 360) + 360) % 360;
  if (op.axis === 1) {
    if (angle === 90) return [1 - z, y, x];
    if (angle === 180) return [1 - x, y, 1 - z];
    if (angle === 270) return [z, y, 1 - x];
  } else if (op.axis === 0) {
    if (angle === 90) return [x, z, 1 - y];
    if (angle === 180) return [x, 1 - y, 1 - z];
    if (angle === 270) return [x, 1 - z, y];
  } else {
    if (angle === 90) return [y, 1 - x, z];
    if (angle === 180) return [1 - x, 1 - y, z];
    if (angle === 270) return [1 - y, x, z];
  }
  return p;
}

function inverse(op: Op): Op {
  return "flip" in op ? op : { axis: op.axis, angle: -op.angle };
}

function reverseWinding(piece: Piece) {
  [piece.v[0], piece.v[1], piece.v[2], piece.v[3]] = [
    piece.v[1],
    piece.v[0],
    piece.v[3],
    piece.v[2],
  ];
}

class Assembly {
  readonly ops: Op[] = [];

  rotateX(angle: number): Assembly {
    if (angle % 360 !== 0) this.ops.push({ axis: 0, angle });
    return this;
  }

  rotateY(angle: number): Assembly {
    if (angle % 360 !== 0) this.ops.push({ axis: 1, angle });
    return this;
  }

  rotateZ(angle: number): Assembly {
    if (angle % 360 !== 0) this.ops.push({ axis: 2, angle });
    return this;
  }

  flipX(flip: boolean): Assembly {
    if (flip) this.ops.push({ flip: 0 });
    return this;
  }

  flipY(flip: boolean): Assembly {
    if (flip) this.ops.push({ flip: 1 });
    return this;
  }

  flipZ(flip: boolean): Assembly {
    if (flip) this.ops.push({ flip: 2 });
    return this;
  }

  point(p: Vec3): Vec3 {
    return this.ops.reduce((at, op) => applyOp(op, at), p);
  }

  vector(v: Vec3): Vec3 {
    return sub(this.point(add(v, CENTER)), CENTER);
  }

  box(box: Box): Box {
    const a = this.point(box.min);
    const b = this.point(box.max);
    return new Box(
      [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.min(a[2], b[2])],
      [Math.max(a[0], b[0]), Math.max(a[1], b[1]), Math.max(a[2], b[2])],
    );
  }

  faces(faces: Faces): Faces {
    const mapped = cull();
    for (const face of FACES) {
      if (faces[face]) mapped[faceOf(this.vector(NORMALS[face]))] = true;
    }
    return mapped;
  }

  forward(piece: Piece) {
    for (const op of this.ops) this.apply(op, piece);
  }

  backward(piece: Piece) {
    for (let at = this.ops.length - 1; at >= 0; at--) {
      this.apply(inverse(this.ops[at]), piece);
    }
  }

  private apply(op: Op, piece: Piece) {
    for (const vertex of piece.v) vertex.pos = applyOp(op, vertex.pos);
    if ("flip" in op) reverseWinding(piece);
  }
}

function assembly(): Assembly {
  return new Assembly();
}

function uvMap(vertices: Vtx[]): (p: Vec3) => [number, number] {
  const origin = vertices[0].pos;
  const [u0, v0] = vertices[0].uv;
  const e1 = sub(vertices[1].pos, origin);
  const e2 = sub(vertices[3].pos, origin);
  const l1 = dot(e1, e1);
  const l2 = dot(e2, e2);
  const du1 = vertices[1].uv[0] - u0;
  const dv1 = vertices[1].uv[1] - v0;
  const du2 = vertices[3].uv[0] - u0;
  const dv2 = vertices[3].uv[1] - v0;
  return (p) => {
    const d = sub(p, origin);
    const s = l1 > 0 ? dot(d, e1) / l1 : 0;
    const t = l2 > 0 ? dot(d, e2) / l2 : 0;
    return [u0 + s * du1 + t * du2, v0 + s * dv1 + t * dv2];
  };
}

function cropAndMove(source: Source, crop: Box, move: Vec3): Piece {
  const uvAt = uvMap(source.v);
  const v = source.v.map(({ pos }) => {
    const clamped: Vec3 = [
      Math.min(crop.max[0], Math.max(crop.min[0], pos[0])),
      Math.min(crop.max[1], Math.max(crop.min[1], pos[1])),
      Math.min(crop.max[2], Math.max(crop.min[2], pos[2])),
    ];
    return { pos: add(clamped, move), uv: uvAt(clamped) };
  });
  return { v, limit: source.limit, color: source.color, noCull: false };
}

function copyOf(source: Source): Piece {
  return {
    v: source.v.map(({ pos, uv }) => ({ pos: [...pos], uv: [...uv] })),
    limit: source.limit,
    color: source.color,
    noCull: false,
  };
}

function onBoundary(piece: Piece, face: Face): boolean {
  const normal = NORMALS[face];
  const axis = normal[1] !== 0 ? 1 : normal[0] !== 0 ? 0 : 2;
  const target = normal[axis] > 0 ? 1 : 0;
  return piece.v.every(
    (vertex) => Math.abs(vertex.pos[axis] - target) <= EPSILON,
  );
}

const noCull: QuadTransform = (piece) => {
  piece.noCull = true;
  return true;
};

function slope(
  face: Face,
  height: (a: number, b: number) => number,
): QuadTransform {
  const normal = NORMALS[face];
  const axis = normal[1] !== 0 ? 1 : normal[0] !== 0 ? 0 : 2;
  const positive = normal[axis] > 0;
  return (piece) => {
    for (const vertex of piece.v) {
      const [x, y, z] = vertex.pos;
      const [a, b] = axis === 0 ? [y, z] : axis === 1 ? [x, z] : [x, y];
      let output = height(a * 16, b * 16) / 16;
      if (Math.abs(output) < EPSILON) output = EPSILON;
      vertex.pos[axis] = positive
        ? vertex.pos[axis] * output
        : 1 - output * (1 - vertex.pos[axis]);
    }
    return true;
  };
}

function updateUV(...transforms: QuadTransform[]): QuadTransform {
  return (piece) => {
    const before = piece.v.map(({ pos, uv }) => ({
      pos: [...pos] as Vec3,
      uv: [...uv] as [number, number],
    }));
    for (const transform of transforms) transform(piece);
    const uvAt = uvMap(before);
    for (const vertex of piece.v) vertex.uv = uvAt(vertex.pos);
    return true;
  };
}

function scale(pivot: Vec3, by: Vec3): QuadTransform {
  return (piece) => {
    for (const vertex of piece.v) {
      const d = sub(vertex.pos, pivot);
      vertex.pos = add(pivot, [d[0] * by[0], d[1] * by[1], d[2] * by[2]]);
    }
    return true;
  };
}

function rotate(pivot: Vec3, degrees: Vec3): QuadTransform {
  return (piece) => {
    for (const vertex of piece.v) {
      let [x, y, z] = sub(vertex.pos, pivot);
      for (const [axis, angle] of degrees.entries()) {
        if (angle === 0) continue;
        const sin = Math.sin((angle / 180) * Math.PI);
        const cos = Math.cos((angle / 180) * Math.PI);
        if (axis === 0) [y, z] = [y * cos - z * sin, z * cos + y * sin];
        else if (axis === 1) [x, z] = [x * cos + z * sin, z * cos - x * sin];
        else [x, y] = [x * cos - y * sin, y * cos + x * sin];
      }
      vertex.pos = add(pivot, [x, y, z]);
    }
    return true;
  };
}

class Context {
  constructor(
    private readonly source: Source[],
    private readonly out: Piece[],
    private readonly hidden: Cull,
    private readonly boxes: Box[],
  ) {}

  piece(
    transform: Assembly,
    offset: Vec3,
    select: Box,
    culled: Faces,
    ...transforms: QuadTransform[]
  ) {
    const crop = transform.box(select);
    const move = sub(transform.point(offset), transform.point(select.min));
    const skip = transform.faces(culled);
    const from = this.out.length;
    for (const source of this.source) {
      if (skip[source.face]) continue;
      const piece = cropAndMove(source, crop, move);
      if (transforms.length > 0) {
        transform.backward(piece);
        if (!transforms.every((apply) => apply(piece))) continue;
        transform.forward(piece);
      }
      this.keep(piece);
    }
    this.bound(from);
  }

  raw(crop: Box, move: Vec3, skip: (face: Face) => boolean) {
    const from = this.out.length;
    for (const source of this.source) {
      if (skip(source.face)) continue;
      this.keep(cropAndMove(source, crop, move));
    }
    this.bound(from);
  }

  all() {
    const from = this.out.length;
    for (const source of this.source) this.keep(copyOf(source));
    this.bound(from);
  }

  private keep(piece: Piece) {
    if (!piece.noCull) {
      const face = lightFace(piece);
      if (this.hidden[face] && onBoundary(piece, face)) return;
    }
    this.out.push(piece);
  }

  private bound(from: number) {
    if (this.out.length === from) return;
    const min: Vec3 = [Infinity, Infinity, Infinity];
    const max: Vec3 = [-Infinity, -Infinity, -Infinity];
    for (const piece of this.out.slice(from)) {
      for (const vertex of piece.v) {
        for (let axis = 0; axis < 3; axis++) {
          min[axis] = Math.min(min[axis], vertex.pos[axis]);
          max[axis] = Math.max(max[axis], vertex.pos[axis]);
        }
      }
    }
    this.boxes.push(new Box(min, max));
  }
}

function assembleSlope(
  context: Context,
  transform: Assembly,
  minHeight: number,
  maxHeight: number,
) {
  if (minHeight === 0) {
    context.piece(
      transform,
      vec3(0, 0, 0),
      aabb(16, 16, 16),
      cull("north"),
      updateUV(slope("up", (_, b) => map(0, 16, 0, maxHeight, b))),
    );
  } else {
    context.piece(
      transform,
      vec3(0, 0, 0),
      aabb(16, 16, 16),
      cull(),
      updateUV(slope("up", (_, b) => map(0, 16, minHeight, maxHeight, b))),
    );
  }
}

function slopeLayerHeights(layer: number): [number, number] {
  return layer <= 4 ? [0, layer * 4] : [(layer - 4) * 4, 16];
}

const block: Kind = (_, __, c) => c.all();

const layer: Kind = (props, _, c) => {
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

const slice: Kind = (props, _, c) => {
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

const verticalSlice: Kind = (props, _, c) => {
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

const slab: Kind = (props, part, c) => {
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

const halfLayer: Kind = (props, part, c) => {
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

const stackedHalfLayer: Kind = (props, part, c) => {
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

const verticalHalfLayer: Kind = (props, part, c) => {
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

const byteKind: Kind = (props, part, c) => {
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

const cornerSlice: Kind = (props, _, c) => {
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

const headstock: Kind = (props, _, c) => {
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

const verticalStep: Kind = (props, _, c) => {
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

const beam: Kind = (props, _, c) => {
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

const shaft: Kind = (props, _, c) => {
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

const cogwheel: Kind = (props, part, c) => {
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

const slopeKind: Kind = (props, _, c) => {
  const t = assembly()
    .flipY(props.half === "top")
    .rotateY(yRot(props.facing));
  assembleSlope(c, t, 0, 16);
};

const slopeLayer: Kind = (props, _, c) => {
  const t = assembly()
    .rotateY(yRot(props.facing))
    .flipY(props.half === "top");
  assembleSlope(c, t, ...slopeLayerHeights(int(props.layers, 1)));
};

const advancedSlopeLayer: Kind = (props, part, c) => {
  if (props.in_wall !== "true") {
    slopeLayer(props, part, c);
    return;
  }
  const facing = props.facing ?? "south";
  const top = props.half === "top";
  const aroundZ = facing === "east" || facing === "west";
  const wallAngle =
    facing === "north" || facing === "east" ? (top ? 270 : 90) : top ? 90 : 270;
  const t = assembly().rotateY(yRot(facing)).flipY(top);
  if (aroundZ) t.rotateZ(wallAngle);
  else t.rotateX(wallAngle);
  if (props.wall_sideways === "true") {
    const sideways = facing === "north" || facing === "west" ? 270 : 90;
    if (facing === "north" || facing === "south") t.rotateZ(sideways);
    else t.rotateX(sideways);
  }
  assembleSlope(c, t, ...slopeLayerHeights(int(props.layers, 1)));
};

const verticalSlope: Kind = (props, _, c) => {
  const t = assembly().rotateZ(-90).rotateY(yRot(props.facing));
  assembleSlope(c, t, 0, 16);
};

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

const stairs: Kind = (props, _, c) => {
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

const wall: Kind = (props, _, c) => {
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

const trapdoor: Kind = (props, _, c) => {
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

const fenceGate: Kind = (props, _, c) => {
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

const pressurePlate: Kind = (props, _, c) => {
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

const slidingDoor: Kind = (props, _, c) => {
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

const board: Kind = (props, part, c) => {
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

const panel: Kind = (props, _, c) => {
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

const step: Kind = (props, _, c) => {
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

const KINDS: Record<string, Kind> = {
  "copycats:copycat_block": block,
  "copycats:copycat_ghost_block": block,
  "copycats:copycat_layer": layer,
  "copycats:copycat_slice": slice,
  "copycats:copycat_vertical_slice": verticalSlice,
  "copycats:copycat_slab": slab,
  "copycats:copycat_half_layer": halfLayer,
  "copycats:copycat_stacked_half_layer": stackedHalfLayer,
  "copycats:copycat_vertical_half_layer": verticalHalfLayer,
  "copycats:copycat_byte": byteKind,
  "copycats:copycat_corner_slice": cornerSlice,
  "railways:copycat_headstock": headstock,
  "copycats:copycat_vertical_step": verticalStep,
  "copycats:copycat_beam": beam,
  "copycats:copycat_shaft": shaft,
  "copycats:copycat_cogwheel": cogwheel,
  "copycats:copycat_slope": slopeKind,
  "copycats:copycat_slope_layer": slopeLayer,
  "copycats:copycat_vertical_slope": verticalSlope,
  "copycatplusadditions:adv_slope_layer": advancedSlopeLayer,
  "copycats:copycat_stairs": stairs,
  "copycats:copycat_wall": wall,
  "copycats:copycat_trapdoor": trapdoor,
  "copycats:copycat_iron_trapdoor": trapdoor,
  "copycats:copycat_fence_gate": fenceGate,
  "copycats:copycat_stone_pressure_plate": pressurePlate,
  "copycats:copycat_wooden_pressure_plate": pressurePlate,
  "copycats:copycat_light_weighted_pressure_plate": pressurePlate,
  "copycats:copycat_heavy_weighted_pressure_plate": pressurePlate,
  "copycats:copycat_sliding_door": slidingDoor,
  "copycats:copycat_board": board,
  "create:copycat_panel": panel,
  "create:copycat_step": step,
};

const SAME_KIND: Record<string, (material: string) => boolean> = {
  "copycats:copycat_shaft": (material) => material === "create:shaft",
  "copycats:copycat_wall": (material) => material.endsWith("_wall"),
  "copycats:copycat_trapdoor": (material) => material.endsWith("trapdoor"),
  "copycats:copycat_iron_trapdoor": (material) => material.endsWith("trapdoor"),
  "copycats:copycat_fence_gate": (material) => material.endsWith("fence_gate"),
  "copycats:copycat_stone_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_wooden_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_light_weighted_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_heavy_weighted_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_sliding_door": (material) => material.endsWith("_door"),
};

export function isCopycat(block: PaletteBlock): boolean {
  return block.name in KINDS && Object.keys(block.materials).length > 0;
}

export function copycatStateName(
  block: PaletteBlock,
  translucent: Set<string>,
): string {
  if (!isCopycat(block)) return block.name;
  const seeThrough = Object.values(block.materials).some((material) =>
    translucent.has(material.name),
  );
  return `${block.name}${seeThrough ? TRANSLUCENT_COPYCAT : OPAQUE_COPYCAT}`;
}

function sourceOf(
  material: Material,
  props: Properties,
  resources: Resources,
): Source[] {
  const id = Identifier.parse(material.name);
  const definition = resources.getBlockDefinition(id);
  if (!definition) return [];
  let mesh: Mesh;
  try {
    mesh = definition.getMesh(id, props, resources, resources, Cull.none());
  } catch {
    return [];
  }
  return mesh.quads.map((quad) => {
    const vertices = quad.vertices();
    const v = vertices.map((vertex) => ({
      pos: [vertex.pos.x, vertex.pos.y, vertex.pos.z] as Vec3,
      uv: [vertex.texture?.[0] ?? 0, vertex.texture?.[1] ?? 0] as [
        number,
        number,
      ],
    }));
    const piece: Source = {
      v,
      limit: vertices[0].textureLimit ?? [0, 0, 0, 0],
      color: vertices[0].color,
      noCull: false,
      face: "up",
    };
    piece.face = lightFace(piece);
    return piece;
  });
}

function withoutCopycatBase(
  block: PaletteBlock,
  resources: Resources,
): Source[] {
  const [u0, v0, u1, v1] = resources.getTextureUV(
    Identifier.parse(COPYCAT_BASE),
  );
  const inside = (u: number, v: number) =>
    u >= u0 - UV_EPSILON &&
    u <= u1 + UV_EPSILON &&
    v >= v0 - UV_EPSILON &&
    v <= v1 + UV_EPSILON;
  return sourceOf(block, block.properties, resources).filter(
    ({ limit: [a, b, c, d] }) => !(inside(a, b) && inside(c, d)),
  );
}

class Tag {
  constructor(readonly block: PaletteBlock) {}
}

export function copycatTag(block: PaletteBlock): NbtCompound | undefined {
  return isCopycat(block)
    ? (new Tag(block) as unknown as NbtCompound)
    : undefined;
}

export function installCopycats() {
  const original = SpecialRenderers.getBlockMesh;
  const renderers = SpecialRenderers as { getBlockMesh: typeof original };
  renderers.getBlockMesh = (block, nbt, atlas, hidden) =>
    nbt instanceof Tag
      ? assembleCopycat(nbt.block, atlas as Resources, hidden)
      : original(block, nbt, atlas, hidden);
}

function assemble(
  block: PaletteBlock,
  resources: Resources,
  hidden: Cull,
): { pieces: Piece[]; boxes: Box[] } {
  const kind = KINDS[block.name];
  const pieces: Piece[] = [];
  const boxes: Box[] = [];
  if (KEEPS_OWN_MODEL.has(block.name)) {
    new Context(
      withoutCopycatBase(block, resources),
      pieces,
      hidden,
      boxes,
    ).all();
  }
  if (kind) {
    for (const [part, material] of Object.entries(block.materials)) {
      const same = SAME_KIND[block.name]?.(material.name) ?? false;
      const props = same
        ? { ...material.properties, ...block.properties }
        : material.properties;
      const context = new Context(
        sourceOf(material, props, resources),
        pieces,
        hidden,
        boxes,
      );
      if (same) context.all();
      else kind(block.properties, part, context);
    }
  }
  return { pieces, boxes };
}

export function copycatBoxes(
  block: PaletteBlock,
  resources: Resources,
): { min: Vec3; max: Vec3 }[] {
  return assemble(block, resources, Cull.none()).boxes.map((box) => ({
    min: box.min,
    max: box.max,
  }));
}

export function assembleCopycat(
  block: PaletteBlock,
  resources: Resources,
  hidden: Cull,
): Mesh {
  const { pieces } = assemble(block, resources, hidden);
  return new Mesh(
    pieces.map(
      (piece) =>
        new Quad(
          ...(piece.v.map(
            (vertex) =>
              new Vertex(
                new Vector(...vertex.pos),
                [...piece.color],
                [...vertex.uv],
                [...piece.limit],
                undefined,
                undefined,
              ),
          ) as [Vertex, Vertex, Vertex, Vertex]),
        ),
    ),
  );
}

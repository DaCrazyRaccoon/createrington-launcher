import type { Box as PlainBox, Vec3 } from "../vectors";

export type Face = "up" | "down" | "north" | "south" | "east" | "west";
export type Faces = Record<Face, boolean>;
export type Properties = Record<string, string>;

export interface Vtx {
  pos: Vec3;
  uv: [number, number];
}

export interface Piece {
  v: Vtx[];
  limit: [number, number, number, number];
  color: Vec3;
  noCull: boolean;
}

export interface Source extends Piece {
  face: Face;
}

type Op = { axis: 0 | 1 | 2; angle: number } | { flip: 0 | 1 | 2 };

export const EPSILON = 0.02 / 16;
const AXIS_EPSILON = 0.05;
export const CENTER: Vec3 = [0.5, 0.5, 0.5];
export const UNIT = () => new Box([0, 0, 0], [1, 1, 1]);
export const FACES: Face[] = ["up", "down", "north", "south", "east", "west"];
export const NORMALS: Record<Face, Vec3> = {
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
export const OPPOSITE: Record<Face, Face> = {
  up: "down",
  down: "up",
  north: "south",
  south: "north",
  east: "west",
  west: "east",
};
export const CLOCKWISE: Record<string, Face> = {
  north: "east",
  east: "south",
  south: "west",
  west: "north",
};
export const COUNTERCLOCKWISE: Record<string, Face> = {
  north: "west",
  west: "south",
  south: "east",
  east: "north",
};
export const HORIZONTAL: Face[] = ["north", "east", "south", "west"];

export class Box implements PlainBox {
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

export function vec3(x: number, y: number, z: number): Vec3 {
  return [x / 16, y / 16, z / 16];
}

export function aabb(sizeX: number, sizeY: number, sizeZ: number): Box {
  return new Box([0, 0, 0], [sizeX / 16, sizeY / 16, sizeZ / 16]);
}

export function cull(...faces: Face[]): Faces {
  const culled = {} as Faces;
  for (const face of FACES) culled[face] = faces.includes(face);
  return culled;
}

export function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export function sub(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

export function scaled(a: Vec3, by: number): Vec3 {
  return [a[0] * by, a[1] * by, a[2] * by];
}

export function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

export function int(value: string | undefined, fallback: number): number {
  const parsed = Number.parseInt(value ?? "", 10);
  return Number.isNaN(parsed) ? fallback : parsed;
}

export function yRot(facing: string | undefined): number {
  return Y_ROTATION[facing ?? "south"] ?? 0;
}

export function map(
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

export function lightFace(piece: Piece): Face {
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

export class Assembly {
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

export function assembly(): Assembly {
  return new Assembly();
}

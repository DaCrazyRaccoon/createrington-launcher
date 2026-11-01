import { glMatrix, mat4, type vec3 } from "gl-matrix";
import { Identifier } from "deepslate/core";
import { Vector } from "deepslate/math";
import {
  Cull,
  Mesh,
  Quad,
  SpecialRenderers,
  Vertex,
  type Resources,
} from "deepslate/render";
import type { MeshGroup } from "./generated/MeshGroup";

export interface MeshResources extends Resources {
  getMeshModel: (id: string) => MeshGroup[] | undefined;
}

interface Part {
  model: string;
  at: vec3;
  scale?: number;
  axis?: "x" | "z";
}

const BOGEY = "create:block/track/bogey/";
const SHAFT = "create:block/shaft";
const DROP = -1.5 - 1 / 128;
const FRAME_SCALE = 1 - 1 / 512;
const WHITE: [number, number, number] = [1, 1, 1];
const CORNER = 5;
const SHAFT_TURN: Record<"x" | "z", [number, number]> = {
  x: [90, 90],
  z: [90, 180],
};

const SHAFTS: Part[] = [
  { model: SHAFT, at: [-0.5, 0.25, 0], axis: "z" },
  { model: SHAFT, at: [-0.5, 0.25, -1], axis: "z" },
];

const BOGEYS: Record<string, Part[]> = {
  "create:small_bogey": [
    ...SHAFTS,
    { model: `${BOGEY}bogey_frame`, at: [0, 0, 0], scale: FRAME_SCALE },
    { model: `${BOGEY}bogey_wheel`, at: [0, 0.75, 1] },
    { model: `${BOGEY}bogey_wheel`, at: [0, 0.75, -1] },
  ],
  "create:large_bogey": [
    ...SHAFTS,
    { model: SHAFT, at: [-0.5, 0.25, 0.5], axis: "x" },
    { model: SHAFT, at: [-0.5, 0.25, -1.5], axis: "x" },
    { model: `${BOGEY}bogey_drive`, at: [0, 0, 0], scale: FRAME_SCALE },
    { model: `${BOGEY}bogey_drive_belt`, at: [0, 0, 0], scale: FRAME_SCALE },
    { model: `${BOGEY}bogey_drive_piston`, at: [0, 0, 0] },
    { model: `${BOGEY}bogey_drive_wheel`, at: [0, 1, 0] },
    { model: `${BOGEY}bogey_drive_wheel_pin`, at: [0, 1.25, 0] },
  ],
};

export function isBogey(name: string): boolean {
  return name in BOGEYS;
}

function objMesh(groups: MeshGroup[], resources: Resources): Mesh {
  const mesh = new Mesh();
  for (const group of groups) {
    const [u0, v0, u1, v1] = resources.getTextureUV(
      Identifier.parse(group.texture),
    );
    const corner = (at: number) => {
      const [x, y, z, u, v] = group.corners.slice(at, at + CORNER);
      return new Vertex(
        new Vector(x, y, z),
        [...WHITE],
        [u0 + u * (u1 - u0), v0 + v * (v1 - v0)],
        [u0, v0, u1, v1],
        undefined,
        undefined,
      );
    };
    for (
      let at = 0;
      at + 3 * CORNER <= group.corners.length;
      at += 3 * CORNER
    ) {
      const last = at + 2 * CORNER;
      mesh.quads.push(
        new Quad(corner(at), corner(at + CORNER), corner(last), corner(last)),
      );
    }
  }
  return mesh;
}

function shaftMesh(axis: "x" | "z", resources: Resources): Mesh | null {
  const model = resources.getBlockModel(Identifier.parse(SHAFT));
  if (!model) return null;
  const mesh = model.getMesh(resources, Cull.none());
  const [turnX, turnY] = SHAFT_TURN[axis];
  const t = mat4.create();
  mat4.scale(t, t, [1 / 16, 1 / 16, 1 / 16]);
  mat4.translate(t, t, [8, 8, 8]);
  mat4.rotateY(t, t, -glMatrix.toRadian(turnY));
  mat4.rotateX(t, t, -glMatrix.toRadian(turnX));
  mat4.translate(t, t, [-8, -8, -8]);
  return mesh.transform(t);
}

function partMesh(part: Part, resources: MeshResources): Mesh | null {
  if (part.axis) return shaftMesh(part.axis, resources);
  const groups = resources.getMeshModel(part.model);
  return groups ? objMesh(groups, resources) : null;
}

export function bogeyMesh(
  name: string,
  properties: Record<string, string>,
  resources: MeshResources,
): Mesh {
  const mesh = new Mesh();
  const parts = BOGEYS[name];
  if (!parts) return mesh;
  const base = mat4.create();
  mat4.translate(base, base, [0.5, 0.5, 0.5]);
  if (properties.axis === "x") mat4.rotateY(base, base, Math.PI / 2);
  mat4.translate(base, base, [0, DROP, 0]);
  for (const part of parts) {
    const placed = partMesh(part, resources);
    if (!placed) continue;
    const t = mat4.clone(base);
    mat4.translate(t, t, part.at);
    if (part.scale) mat4.scale(t, t, [part.scale, part.scale, part.scale]);
    mesh.merge(placed.transform(t));
  }
  return mesh;
}

export function installBogeys() {
  const original = SpecialRenderers.getBlockMesh;
  const renderers = SpecialRenderers as { getBlockMesh: typeof original };
  renderers.getBlockMesh = (block, nbt, atlas, hidden) => {
    const mesh = original(block, nbt, atlas, hidden);
    const name = block.getName().toString();
    if (!isBogey(name)) return mesh;
    return mesh.merge(
      bogeyMesh(name, block.getProperties(), atlas as MeshResources),
    );
  };
}

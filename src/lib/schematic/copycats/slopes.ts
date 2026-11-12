import { slope, updateUV, type Context, type Kind } from "./context";
import {
  aabb,
  assembly,
  cull,
  int,
  map,
  vec3,
  yRot,
  type Assembly,
} from "./geometry";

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

export const slopeKind: Kind = (props, _, c) => {
  const t = assembly()
    .flipY(props.half === "top")
    .rotateY(yRot(props.facing));
  assembleSlope(c, t, 0, 16);
};

export const slopeLayer: Kind = (props, _, c) => {
  const t = assembly()
    .rotateY(yRot(props.facing))
    .flipY(props.half === "top");
  assembleSlope(c, t, ...slopeLayerHeights(int(props.layers, 1)));
};

export const advancedSlopeLayer: Kind = (props, part, c) => {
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

export const verticalSlope: Kind = (props, _, c) => {
  const t = assembly().rotateZ(-90).rotateY(yRot(props.facing));
  assembleSlope(c, t, 0, 16);
};

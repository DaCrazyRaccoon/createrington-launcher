import { mat4, vec3 } from "gl-matrix";
import type { SubLevel } from "../schematics";
import type { Ray } from "./camera";

type Point = [number, number, number];

export function placementOf(part: SubLevel): mat4 {
  return mat4.fromRotationTranslation(
    mat4.create(),
    part.orientation,
    part.position,
  );
}

export function placed(point: Point, placement: mat4): Point {
  const moved = vec3.transformMat4(vec3.create(), point, placement);
  return [moved[0], moved[1], moved[2]];
}

export function cornersOf(part: SubLevel): Point[] {
  const placement = placementOf(part);
  const corners: Point[] = [];
  for (const x of [0, part.size[0]]) {
    for (const y of [0, part.size[1]]) {
      for (const z of [0, part.size[2]]) {
        corners.push(placed([x, y, z], placement));
      }
    }
  }
  return corners;
}

export function cellAround(point: Point, placement: mat4): Point {
  const [x, y, z] = placed(
    [point[0] + 0.5, point[1] + 0.5, point[2] + 0.5],
    placement,
  );
  return [Math.floor(x), Math.max(0, Math.floor(y)), Math.floor(z)];
}

export function rayInto(ray: Ray, inverse: mat4): Ray {
  const [dx, dy, dz] = ray.direction;
  return {
    origin: placed(ray.origin, inverse),
    direction: [
      inverse[0] * dx + inverse[4] * dy + inverse[8] * dz,
      inverse[1] * dx + inverse[5] * dy + inverse[9] * dz,
      inverse[2] * dx + inverse[6] * dy + inverse[10] * dz,
    ],
  };
}

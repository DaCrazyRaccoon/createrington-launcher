import { mat4 } from "gl-matrix";
import type { Mesh } from "deepslate/render";
import type { Look } from "../theme";
import { FIELD_OF_VIEW, MIN_FAR } from "./camera";
import { SunlitRenderer } from "./lighting";
import type { Vec3 } from "./vectors";

const NEAR = 0.1;
const FLOOR_MARGIN = 32;
export const FLOOR_LINE: Record<Look, Vec3> = {
  dark: [0.28, 0.28, 0.32],
  oled: [0.28, 0.28, 0.32],
  light: [0.76, 0.76, 0.79],
};
export const BACKDROP: Record<Look, Vec3> = {
  dark: [15 / 255, 15 / 255, 19 / 255],
  oled: [0, 0, 0],
  light: [244 / 255, 244 / 255, 246 / 255],
};

export class SceneRenderer extends SunlitRenderer {
  aspect?: number;
  far?: number;

  protected getPerspective(): mat4 {
    const projection = mat4.create();
    mat4.perspective(
      projection,
      FIELD_OF_VIEW,
      this.aspect ?? 1,
      NEAR,
      this.far ?? MIN_FAR,
    );
    return projection;
  }
}

export function floorMesh(
  gl: WebGLRenderingContext,
  mesh: Mesh,
  width: number,
  length: number,
  line: Vec3,
): Mesh {
  mesh.clear();
  const margin = Math.max(FLOOR_MARGIN, Math.max(width, length));
  for (let x = -margin; x <= width + margin; x++) {
    mesh.addLine(x, 0, -margin, x, 0, length + margin, line);
  }
  for (let z = -margin; z <= length + margin; z++) {
    mesh.addLine(-margin, 0, z, width + margin, 0, z, line);
  }
  return mesh.rebuild(gl, { pos: true, color: true });
}

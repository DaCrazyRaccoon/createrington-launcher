import type { SkinVariant } from "../generated/SkinVariant";
import {
  FLOATS_PER_VERTEX,
  meshOf,
  SHEET_SIDE,
  VIEW,
  type Mesh,
} from "./parts";

export interface SkinPose {
  yaw: number;
  pitch: number;
  zoom: number;
  outer: boolean;
  flat: boolean;
}

export interface SkinRenderer {
  canvas: HTMLCanvasElement;
  show: (sheet: TexImageSource) => void;
  draw: (
    variant: SkinVariant,
    pose: SkinPose,
    width: number,
    height: number,
  ) => void;
  dispose: () => void;
}

const WIDEST_FIT = 0.56;

const VERTEX = `
attribute vec3 position;
attribute vec2 texel;
attribute vec3 facing;
attribute vec4 rim;
uniform float yaw;
uniform float pitch;
uniform float aspect;
uniform float ortho;
uniform float zoom;
uniform vec2 view;
varying vec2 at;
varying vec4 within;
varying float lit;
void main() {
  vec3 q = position - vec3(0.0, 16.0, 0.0);
  float cy = cos(yaw);
  float sy = sin(yaw);
  q = vec3(cy * q.x + sy * q.z, q.y, cy * q.z - sy * q.x);
  float cx = cos(pitch);
  float sx = sin(pitch);
  q = vec3(q.x, cx * q.y - sx * q.z, sx * q.y + cx * q.z);
  if (ortho > 0.5) {
    gl_Position = vec4(2.0 * q.x / view.x, 2.0 * q.y / view.y, -q.z / 40.0, 1.0);
  } else {
    float w = 74.0 - q.z;
    float size = 3.5 * zoom * min(1.0, aspect / ${WIDEST_FIT});
    gl_Position = vec4(size * q.x / aspect, size * q.y, -q.z / 30.0 * w, w);
  }
  vec3 n = vec3(cy * facing.x + sy * facing.z, facing.y, cy * facing.z - sy * facing.x);
  n = vec3(n.x, cx * n.y - sx * n.z, sx * n.y + cx * n.z);
  at = texel;
  within = rim;
  lit = min(1.0, 0.6 + 0.4 * max(n.z, 0.0) + 0.1 * max(n.y, 0.0));
}`;

const SMOOTH =
  "#extension GL_OES_standard_derivatives : enable\n#define SMOOTH\n";

const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D sheet;
uniform float solid;
varying vec2 at;
varying vec4 within;
varying float lit;
void main() {
#ifdef SMOOTH
  vec2 edge = floor(at + 0.5);
  vec2 spot = edge + clamp((at - edge) / max(fwidth(at), vec2(0.0001)), -0.5, 0.5);
#else
  vec2 spot = floor(at) + 0.5;
#endif
  vec4 colour = texture2D(sheet, clamp(spot, within.xy, within.zw) / ${SHEET_SIDE}.0);
  if (solid > 0.5) {
    vec3 seen = colour.a > 0.0 ? colour.rgb / colour.a : vec3(0.0);
    gl_FragColor = vec4(seen * lit, 1.0);
  } else {
    if (colour.a < 0.004) discard;
    gl_FragColor = vec4(colour.rgb * lit, colour.a);
  }
}`;

const STRIDE = FLOATS_PER_VERTEX * Float32Array.BYTES_PER_ELEMENT;
const ATTRIBUTES: [name: string, size: number, offset: number][] = [
  ["position", 3, 0],
  ["texel", 2, 3],
  ["facing", 3, 5],
  ["rim", 4, 8],
];

interface Built {
  mesh: Mesh;
  buffer: WebGLBuffer | null;
}

function compiled(
  gl: WebGLRenderingContext,
  type: number,
  source: string,
): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  return shader;
}

export function createSkinRenderer(
  canvas: HTMLCanvasElement = document.createElement("canvas"),
): SkinRenderer | null {
  const gl = canvas.getContext("webgl", { alpha: true, antialias: true });
  if (!gl) return null;
  const smooth = gl.getExtension("OES_standard_derivatives") !== null;
  const vertex = compiled(gl, gl.VERTEX_SHADER, VERTEX);
  const fragment = compiled(
    gl,
    gl.FRAGMENT_SHADER,
    smooth ? SMOOTH + FRAGMENT : FRAGMENT,
  );
  const program = gl.createProgram();
  if (!vertex || !fragment || !program) return null;
  gl.attachShader(program, vertex);
  gl.attachShader(program, fragment);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  gl.clearColor(0, 0, 0, 0);

  const texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, texture);
  const filter = smooth ? gl.LINEAR : gl.NEAREST;
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

  const uniform = (name: string) => gl.getUniformLocation(program, name);
  const uniforms = {
    yaw: uniform("yaw"),
    pitch: uniform("pitch"),
    aspect: uniform("aspect"),
    ortho: uniform("ortho"),
    zoom: uniform("zoom"),
    view: uniform("view"),
    solid: uniform("solid"),
  };
  const built = new Map<SkinVariant, Built>();
  let bound: SkinVariant | null = null;

  const bind = (variant: SkinVariant): Mesh => {
    let entry = built.get(variant);
    if (!entry) {
      const mesh = meshOf(variant);
      const buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, mesh.vertices, gl.STATIC_DRAW);
      entry = { mesh, buffer };
      built.set(variant, entry);
      bound = null;
    }
    if (bound !== variant) {
      gl.bindBuffer(gl.ARRAY_BUFFER, entry.buffer);
      for (const [name, size, offset] of ATTRIBUTES) {
        const location = gl.getAttribLocation(program, name);
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(
          location,
          size,
          gl.FLOAT,
          false,
          STRIDE,
          offset * Float32Array.BYTES_PER_ELEMENT,
        );
      }
      bound = variant;
    }
    return entry.mesh;
  };

  return {
    canvas,
    show(sheet) {
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        sheet,
      );
    },
    draw(variant, pose, width, height) {
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
      const mesh = bind(variant);
      gl.viewport(0, 0, width, height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.uniform1f(uniforms.yaw, pose.yaw);
      gl.uniform1f(uniforms.pitch, pose.pitch);
      gl.uniform1f(uniforms.aspect, width / height);
      gl.uniform1f(uniforms.ortho, pose.flat ? 1 : 0);
      gl.uniform1f(uniforms.zoom, pose.zoom);
      gl.uniform2f(uniforms.view, VIEW.width, VIEW.height);
      gl.uniform1f(uniforms.solid, 1);
      gl.drawArrays(gl.TRIANGLES, 0, mesh.inner);
      if (!pose.outer) return;
      gl.uniform1f(uniforms.solid, 0);
      gl.drawArrays(gl.TRIANGLES, mesh.inner, mesh.all - mesh.inner);
    },
    dispose() {
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    },
  };
}

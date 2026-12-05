import type { SkinVariant } from "../generated/SkinVariant";
import {
  BOX_VERTICES,
  boxStartOf,
  EVERY_PART,
  FLOATS_PER_VERTEX,
  meshOf,
  partsOf,
  SHEET_SIDE,
  VIEW,
  type Layer,
  type Mesh,
  type Part,
  type Vector,
} from "./parts";
import {
  EYE,
  lookOf,
  placedOf,
  standingFit,
  STANDING_CENTRE,
  transposed,
  type Spot,
  type Stance,
} from "./pose";

export interface SkinPose {
  yaw: number;
  pitch: number;
  zoom: number;
  outer: boolean;
  flat: boolean;
}

export interface SkinScene {
  stance: Stance;
  centre: Vector;
  fit: number;
  pan: Spot;
  marks: readonly Spot[];
  glow: number;
}

export interface SkinRenderer {
  canvas: HTMLCanvasElement;
  show: (sheet: TexImageSource) => void;
  light: (lit: TexImageSource) => void;
  draw: (
    variant: SkinVariant,
    pose: SkinPose,
    width: number,
    height: number,
    scene?: SkinScene,
  ) => void;
  dispose: () => void;
}

const DEPTH = 60;
const NOWHERE: Spot = [-9, -9];

const VERTEX = `
attribute vec3 position;
attribute vec2 texel;
attribute vec3 facing;
attribute vec4 rim;
uniform mat3 turn;
uniform vec3 pivot;
uniform vec3 shift;
uniform mat3 look;
uniform vec3 centre;
uniform float aspect;
uniform float ortho;
uniform float scale;
uniform vec2 pan;
uniform vec2 view;
varying vec2 at;
varying vec4 within;
varying float lit;
void main() {
  vec3 q = look * (turn * (position - pivot) + pivot + shift - centre);
  if (ortho > 0.5) {
    gl_Position = vec4(2.0 * q.x / view.x, 2.0 * q.y / view.y, -q.z / 40.0, 1.0);
  } else {
    float w = (${EYE}.0 - q.z) / ${EYE}.0;
    gl_Position = vec4(scale * q.x / aspect + pan.x * w, scale * q.y + pan.y * w, -q.z / ${DEPTH}.0 * w, w);
  }
  vec3 n = look * (turn * facing);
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
uniform sampler2D lifted;
uniform float solid;
uniform float dim;
uniform float glow;
uniform vec2 markA;
uniform vec2 markB;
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
  vec2 held = clamp(at, within.xy - 0.5, within.zw + 0.499);
  vec2 cell = floor(held);
  float ring = 0.0;
  if (distance(cell, markA) < 0.5 || distance(cell, markB) < 0.5) {
    vec2 part = fract(held);
    float border = min(min(part.x, 1.0 - part.x), min(part.y, 1.0 - part.y));
    ring = border < 0.1 ? 1.0 : (border < 0.2 ? 0.5 : 0.0);
  }
  float lift = texture2D(lifted, (cell + 0.5) / ${SHEET_SIDE}.0).a * glow;
  if (solid > 0.5) {
    vec3 seen = colour.a > 0.0 ? colour.rgb / colour.a : vec3(0.0);
    seen = mix(seen, vec3(dot(seen, vec3(0.3, 0.6, 0.1))) * 0.45, dim);
    seen = mix(seen * lit, vec3(1.0), lift);
    if (ring > 0.75) seen = vec3(1.0);
    else if (ring > 0.25) seen = vec3(0.0);
    gl_FragColor = vec4(seen, 1.0);
  } else {
    if (ring > 0.75) {
      gl_FragColor = vec4(1.0);
      return;
    }
    if (ring > 0.25) {
      gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0);
      return;
    }
    if (colour.a < 0.004) discard;
    gl_FragColor = vec4(mix(colour.rgb * lit, vec3(colour.a), lift), colour.a);
  }
}`;

const STRIDE = FLOATS_PER_VERTEX * Float32Array.BYTES_PER_ELEMENT;
const ATTRIBUTES: [name: string, size: number, offset: number][] = [
  ["position", 3, 0],
  ["texel", 2, 3],
  ["facing", 3, 5],
  ["rim", 4, 8],
];
const UNIFORMS = [
  "turn",
  "pivot",
  "shift",
  "look",
  "centre",
  "aspect",
  "ortho",
  "scale",
  "pan",
  "view",
  "sheet",
  "lifted",
  "solid",
  "dim",
  "glow",
  "markA",
  "markB",
] as const;

interface Built {
  mesh: Mesh;
  parts: Part[];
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

function standing(layer: Layer): Stance {
  return { shown: EVERY_PART, layer, apart: 0, aims: [] };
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
  // Premultiplied all the way: straight alpha with antialiasing darkens every edge.
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  gl.clearColor(0, 0, 0, 0);

  const textureAt = (unit: number, filter: number) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  };
  textureAt(1, gl.NEAREST);
  gl.texImage2D(
    gl.TEXTURE_2D,
    0,
    gl.RGBA,
    1,
    1,
    0,
    gl.RGBA,
    gl.UNSIGNED_BYTE,
    new Uint8Array(4),
  );
  textureAt(0, smooth ? gl.LINEAR : gl.NEAREST);

  const uniforms = Object.fromEntries(
    UNIFORMS.map((name) => [name, gl.getUniformLocation(program, name)]),
  ) as Record<(typeof UNIFORMS)[number], WebGLUniformLocation | null>;
  gl.uniform1i(uniforms.sheet, 0);
  gl.uniform1i(uniforms.lifted, 1);
  const built = new Map<SkinVariant, Built>();
  let bound: SkinVariant | null = null;

  const bind = (variant: SkinVariant): Built => {
    let entry = built.get(variant);
    if (!entry) {
      const mesh = meshOf(variant);
      const buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, mesh.vertices, gl.STATIC_DRAW);
      entry = { mesh, parts: partsOf(variant), buffer };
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
    return entry;
  };

  return {
    canvas,
    show(sheet) {
      gl.activeTexture(gl.TEXTURE0);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        sheet,
      );
    },
    light(lit) {
      gl.activeTexture(gl.TEXTURE1);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, lit);
      gl.activeTexture(gl.TEXTURE0);
    },
    draw(variant, pose, width, height, scene) {
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
      const { parts } = bind(variant);
      const aspect = width / height;
      const stance = scene?.stance ?? standing(pose.outer ? "both" : "base");
      const marks = scene?.marks ?? [];
      gl.viewport(0, 0, width, height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.uniformMatrix3fv(
        uniforms.look,
        false,
        transposed(lookOf(pose.yaw, pose.pitch)),
      );
      gl.uniform3fv(uniforms.centre, scene?.centre ?? STANDING_CENTRE);
      gl.uniform1f(uniforms.aspect, aspect);
      gl.uniform1f(uniforms.ortho, pose.flat ? 1 : 0);
      gl.uniform1f(
        uniforms.scale,
        (scene?.fit ?? standingFit(aspect)) * pose.zoom,
      );
      gl.uniform2fv(uniforms.pan, scene?.pan ?? [0, 0]);
      gl.uniform2f(uniforms.view, VIEW.width, VIEW.height);
      gl.uniform1f(uniforms.glow, scene?.glow ?? 0);
      gl.uniform2fv(uniforms.markA, marks[0] ?? NOWHERE);
      gl.uniform2fv(uniforms.markB, marks[1] ?? NOWHERE);
      const layer = (outer: boolean) => {
        parts.forEach((part, index) => {
          if (!stance.shown.has(index)) return;
          const { turn, shift } = placedOf(
            part,
            stance.aims[index] ?? null,
            stance.apart,
          );
          gl.uniformMatrix3fv(uniforms.turn, false, transposed(turn));
          gl.uniform3fv(uniforms.pivot, part.pivot);
          gl.uniform3fv(uniforms.shift, shift);
          gl.drawArrays(gl.TRIANGLES, boxStartOf(index, outer), BOX_VERTICES);
        });
      };
      // The game draws the body layer opaque: blended, its half-transparent pixels would be
      // see-through here and not in the game.
      gl.uniform1f(uniforms.solid, 1);
      gl.uniform1f(uniforms.dim, stance.layer === "outer" ? 1 : 0);
      layer(false);
      if (stance.layer === "base") return;
      gl.uniform1f(uniforms.solid, 0);
      layer(true);
    },
    dispose() {
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    },
  };
}

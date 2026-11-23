import { BUILT } from "../animation";

const SKY = 0.68;
const GROUND = 0.36;
const SUNLIGHT = 0.42;
const DIMMED = 0.22;
const DROP_BLOCKS = 1.5;
const EXPLODE_SPREAD = 0.35;
const GHOST_ALPHA = 0.16;
const NEARLY_BUILT = BUILT - 0.5;

const HIGHLIGHT_DECL = `
  uniform highp float highlighted;
  varying highp float vMine;
`;

const HIGHLIGHT_VERTEX = `
    float mine = (highlighted < 0.0 || abs(blockPos.x - highlighted) < 0.5) ? 1.0 : 0.0;
    float dim = mine > 0.5 ? 1.0 : ${DIMMED.toFixed(3)};
    vMine = mine;
`;

const GHOST_DECL = `
  uniform highp float ghost;
  varying highp float vMine;
`;

const GHOST_FRAGMENT = `
    if (ghost > 0.5 && ghost < 1.5 && vMine < 0.5) discard;
    if (ghost > 1.5 && vMine > 0.5) discard;
    float alpha = ghost > 1.5 ? texColor.a * ${GHOST_ALPHA.toFixed(3)} : texColor.a;
`;

const ANIMATION_DECL = `
  uniform highp float build;
  uniform highp float span;
  uniform highp float explode;
  uniform highp vec3 extent;
  uniform highp vec3 whole;
  uniform highp mat4 mModel;

  vec4 animated(vec4 point) {
    if (build > ${NEARLY_BUILT.toFixed(1)} && explode < 0.001) return mModel * point;
    float row = floor((blockPos.y + 0.5) / extent.z);
    float column = floor((row + 0.5) / extent.y);
    vec3 mid = vec3(column, row - column * extent.y, blockPos.y - row * extent.z) + 0.5;
    float t = clamp((build - blockPos.z) / span, 0.0, 1.0);
    float grow = t * t * (3.0 - 2.0 * t);
    vec3 center = (mModel * vec4(mid, 1.0)).xyz;
    vec3 placed = (mModel * vec4(mid + (point.xyz - mid) * grow, 1.0)).xyz;
    placed.y += (1.0 - grow) * ${DROP_BLOCKS.toFixed(3)};
    vec3 away = vec3(center.x - whole.x * 0.5, center.y, center.z - whole.z * 0.5);
    placed += away * explode * ${EXPLODE_SPREAD.toFixed(3)};
    return vec4(placed, 1.0);
  }

  vec3 turned(vec3 direction) {
    return (mModel * vec4(direction, 0.0)).xyz;
  }
`;

export const SUN_VERTEX = `
  attribute vec4 vertPos;
  attribute vec2 texCoord;
  attribute vec4 texLimit;
  attribute vec3 vertColor;
  attribute vec3 normal;
  attribute vec3 blockPos;

  uniform mat4 mView;
  uniform mat4 mProj;
  uniform mat4 mLight;
  uniform highp vec3 sunDir;
  uniform highp float normalOffset;
${HIGHLIGHT_DECL}
${ANIMATION_DECL}

  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp vec3 vNormal;
  varying highp float vOcclusion;
  varying highp vec4 vShadowPos;

  void main(void) {
    vec4 placed = animated(vertPos);
    gl_Position = mProj * mView * placed;
    vTexCoord = texCoord;
    vTexLimit = texLimit;
${HIGHLIGHT_VERTEX}
    vTintColor = vertColor * dim;
    float occlusion = length(normal);
    vec3 n = turned(normal / max(occlusion, 0.0001));
    vNormal = n;
    vOcclusion = occlusion;
    float slope = 1.0 - max(dot(n, sunDir), 0.0);
    vec3 offset = n * normalOffset * (0.5 + slope);
    vShadowPos = mLight * vec4(placed.xyz + offset, 1.0);
  }
`;

export const SUN_FRAGMENT = `
  precision highp float;
  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp vec3 vNormal;
  varying highp float vOcclusion;
  varying highp vec4 vShadowPos;

  uniform sampler2D sampler;
  uniform sampler2D shadowMap;
${GHOST_DECL}
  uniform highp float pixelSize;
  uniform highp float shadowTexel;
  uniform highp float shadowBias;
  uniform highp vec3 sunDir;
  uniform highp vec3 sunColor;
  uniform highp vec3 skyColor;

  float unpack(vec4 stored) {
    return dot(stored, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 1.0 / 16581375.0));
  }

  float sunlight(vec3 shadow) {
    if (shadow.x < 0.0 || shadow.x > 1.0 || shadow.y < 0.0 || shadow.y > 1.0 || shadow.z > 1.0) {
      return 1.0;
    }
    float lit = 0.0;
    for (int dx = -1; dx <= 1; dx++) {
      for (int dy = -1; dy <= 1; dy++) {
        vec2 at = shadow.xy + vec2(float(dx), float(dy)) * shadowTexel;
        lit += unpack(texture2D(shadowMap, at)) < shadow.z ? 0.0 : 1.0;
      }
    }
    return lit / 9.0;
  }

  void main(void) {
    vec4 texColor = texture2D(sampler, clamp(vTexCoord,
      vTexLimit.xy + vec2(0.5, 0.5) * pixelSize,
      vTexLimit.zw - vec2(0.5, 0.5) * pixelSize
    ));
    if (texColor.a < 0.01) discard;
    vec3 normal = normalize(vNormal);
    float facing = dot(normal, sunDir);
    float sun = 0.0;
    if (facing > 0.0) {
      vec3 shadow = vShadowPos.xyz / vShadowPos.w * 0.5 + 0.5;
      sun = facing * sunlight(shadow - vec3(0.0, 0.0, shadowBias));
    }
    float sky = normal.y * 0.5 + 0.5;
    float ambient = ${GROUND.toFixed(3)} + ${(SKY - GROUND).toFixed(3)} * sky;
    vec3 light = (ambient * skyColor + ${SUNLIGHT.toFixed(3)} * sun * sunColor) * vOcclusion;
${GHOST_FRAGMENT}
    gl_FragColor = vec4(texColor.rgb * vTintColor * light, alpha);
  }
`;

export const FLAT_VERTEX = `
  attribute vec4 vertPos;
  attribute vec2 texCoord;
  attribute vec4 texLimit;
  attribute vec3 vertColor;
  attribute vec3 normal;
  attribute vec3 blockPos;

  uniform mat4 mView;
  uniform mat4 mProj;
${HIGHLIGHT_DECL}
${ANIMATION_DECL}

  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp float vLighting;

  void main(void) {
    gl_Position = mProj * mView * animated(vertPos);
    vTexCoord = texCoord;
    vTexLimit = texLimit;
${HIGHLIGHT_VERTEX}
    vTintColor = vertColor * dim;
    vec3 n = turned(normalize(normal));
    vLighting = n.y * 0.2 + abs(n.z) * 0.1 + 0.8;
  }
`;

export const FLAT_FRAGMENT = `
  precision highp float;
  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp float vLighting;

  uniform sampler2D sampler;
  uniform highp float pixelSize;
${GHOST_DECL}

  void main(void) {
    vec4 texColor = texture2D(sampler, clamp(vTexCoord,
      vTexLimit.xy + vec2(0.5, 0.5) * pixelSize,
      vTexLimit.zw - vec2(0.5, 0.5) * pixelSize
    ));
    if (texColor.a < 0.01) discard;
${GHOST_FRAGMENT}
    gl_FragColor = vec4(texColor.xyz * vTintColor * vLighting, alpha);
  }
`;

export const DEPTH_VERTEX = `
  attribute vec4 vertPos;
  attribute vec2 texCoord;
  attribute vec4 texLimit;
  attribute vec3 blockPos;

  uniform mat4 mView;
  uniform mat4 mProj;
${ANIMATION_DECL}

  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;

  void main(void) {
    gl_Position = mProj * mView * animated(vertPos);
    vTexCoord = texCoord;
    vTexLimit = texLimit;
  }
`;

export const DEPTH_FRAGMENT = `
  precision highp float;
  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;

  uniform sampler2D sampler;
  uniform highp float pixelSize;

  vec4 pack(float depth) {
    vec4 split = fract(depth * vec4(1.0, 255.0, 65025.0, 16581375.0));
    return split - split.yzww * vec4(1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0);
  }

  void main(void) {
    vec4 texColor = texture2D(sampler, clamp(vTexCoord,
      vTexLimit.xy + vec2(0.5, 0.5) * pixelSize,
      vTexLimit.zw - vec2(0.5, 0.5) * pixelSize
    ));
    if (texColor.a < 0.5) discard;
    gl_FragColor = pack(gl_FragCoord.z);
  }
`;

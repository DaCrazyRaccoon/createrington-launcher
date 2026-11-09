import type { mat4 } from "gl-matrix";
import { Identifier } from "deepslate/core";
import type { Resources } from "deepslate/render";
import type { SchematicView } from "../schematics";
import { vec3Transform } from "./camera";
import { copycatBoxes, isCopycat } from "./copycats";
import { variantTransform } from "./parts";
import type { Box } from "./walking";

interface ModelElements {
  elements?: { from: number[]; to: number[] }[];
}

const NO_COLLISION =
  /(^|_)(grass|fern|torch|rail|sign|banner|button|lever|pressure_plate|wire|tripwire|hook|vine|vines|kelp|seagrass|water|lava|bush|lily_pad|roots|sprouts|fungus|mushroom|wart|leaf_litter|cobweb|ladder|scaffolding|tulip|orchid|dandelion|poppy|bluet|allium|lilac|peony|cornflower|daisy|lily_of_the_valley|torchflower|pitcher_plant|sunflower|bamboo|sugar_cane|wheat|carrots|potatoes|beetroots|cocoa|stem|flower|pickle|fire|portal|light|structure_void|barrier|air)$/;
export const WHOLE_BLOCK: Box = { min: [0, 0, 0], max: [1, 1, 1] };

function insideBlock({ min, max }: Box): Box | null {
  const low = min.map((value) => Math.max(0, value)) as Box["min"];
  const high = max.map((value) => Math.min(1, value)) as Box["max"];
  const thin = [0, 1, 2].some((axis) => high[axis] - low[axis] < 1 / 32);
  return thin ? null : { min: low, max: high };
}

function elementBox(from: number[], to: number[], transform: mat4): Box | null {
  const min: [number, number, number] = [Infinity, Infinity, Infinity];
  const max: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  for (const corner of [from, to]) {
    for (const other of [from, to]) {
      for (const third of [from, to]) {
        const point = [corner[0] / 16, other[1] / 16, third[2] / 16] as [
          number,
          number,
          number,
        ];
        const turned = vec3Transform(point, transform);
        for (let axis = 0; axis < 3; axis++) {
          min[axis] = Math.min(min[axis], turned[axis]);
          max[axis] = Math.max(max[axis], turned[axis]);
        }
      }
    }
  }
  const thin = [0, 1, 2].some((axis) => max[axis] - min[axis] < 1 / 32);
  return thin ? null : { min, max };
}

export function blockShapes(
  block: SchematicView["palette"][number],
  resources: Resources,
): Box[] {
  if (isCopycat(block)) return copycatBoxes(block, resources);
  const id = Identifier.parse(block.name);
  if (NO_COLLISION.test(id.path)) return [];
  const definition = resources.getBlockDefinition(id);
  if (!definition) return [WHOLE_BLOCK];
  let variants;
  try {
    variants = definition.getModelVariants(block.properties);
  } catch {
    return [WHOLE_BLOCK];
  }
  const boxes: Box[] = [];
  let described = false;
  for (const variant of variants) {
    const model = resources.getBlockModel(Identifier.parse(variant.model));
    const elements = (model as ModelElements | null)?.elements;
    if (!elements) continue;
    described = true;
    const transform = variantTransform(variant.x ?? 0, variant.y ?? 0);
    for (const element of elements) {
      const box = elementBox(element.from, element.to, transform);
      if (box) boxes.push(box);
    }
  }
  for (const part of block.parts) {
    const model = resources.getBlockModel(Identifier.parse(part.model));
    const elements = (model as ModelElements | null)?.elements;
    if (!elements) continue;
    described = true;
    const transform = new Float32Array(part.transform) as mat4;
    for (const element of elements) {
      const box = elementBox(element.from, element.to, transform);
      const inside = box && insideBlock(box);
      if (inside) boxes.push(inside);
    }
  }
  return described ? boxes : [WHOLE_BLOCK];
}

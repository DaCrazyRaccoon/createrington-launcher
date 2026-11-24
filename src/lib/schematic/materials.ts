import type { Identifier } from "deepslate/core";
import { BlockDefinition, BlockModel } from "deepslate/render";
import { getAtlasBytes, type SchematicView } from "../schematics";
import { TRANSLUCENT_COPYCAT } from "./copycats";
import { meshPieces, type MeshResources } from "./parts";

export async function loadAtlas(key: string): Promise<ImageData> {
  const image = await createImageBitmap(
    new Blob([await getAtlasBytes(key)], { type: "image/png" }),
  );
  try {
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("no 2d context for the texture atlas");
    context.drawImage(image, 0, 0);
    return context.getImageData(0, 0, canvas.width, canvas.height);
  } finally {
    image.close();
  }
}

export function resourcesOf(
  view: SchematicView,
  atlas: ImageData,
  meshData: ArrayBuffer | null,
): MeshResources {
  const definitions = new Map<string, BlockDefinition>();
  for (const [id, json] of Object.entries(view.blockstates)) {
    definitions.set(id, BlockDefinition.fromJson(json));
  }
  const models = new Map<string, BlockModel>();
  for (const [id, json] of Object.entries(view.models)) {
    models.set(id, BlockModel.fromJson(json));
  }
  const modelOf = (id: Identifier) => models.get(id.toString()) ?? null;
  for (const model of models.values())
    model.flatten({ getBlockModel: modelOf });
  const opaque = new Set(view.opaque);
  const translucent = new Set(view.translucent);
  const missingTile = 16 / atlas.width;
  const meshes = meshPieces(view.meshes, meshData);
  return {
    getBlockDefinition: (id) => definitions.get(id.toString()) ?? null,
    getBlockModel: modelOf,
    getTextureAtlas: () => atlas,
    getTextureUV: (id) =>
      view.textures[id.toString()] ?? [0, 0, missingTile, missingTile],
    getPixelSize: () => 1 / atlas.width,
    getBlockFlags: (id) => ({
      opaque: opaque.has(id.toString()),
      semi_transparent:
        translucent.has(id.toString()) || id.path.endsWith(TRANSLUCENT_COPYCAT),
    }),
    getBlockProperties: () => null,
    getDefaultBlockProperties: () => null,
    getMeshModel: (id) => meshes.get(id),
  };
}

import type { ContentKind } from "../generated/ContentKind";
import type { PackFolder } from "../generated/PackFolder";

interface KindLabels {
  one: string;
  many: string;
}

const KIND_LABELS: Partial<Record<ContentKind, KindLabels>> = {
  mod: { one: "Mod", many: "Mods" },
  resourcepack: { one: "Resource pack", many: "Resource packs" },
  shader: { one: "Shader", many: "Shaders" },
  modpack: { one: "Modpack", many: "Modpacks" },
};

export const KIND_OF_FOLDER: Record<PackFolder, ContentKind> = {
  mods: "mod",
  resourcepacks: "resourcepack",
  shaderpacks: "shader",
};

export const PACK_FOLDERS = Object.keys(KIND_OF_FOLDER) as PackFolder[];

export function kindLabel(kind: ContentKind): string {
  return KIND_LABELS[kind]?.one ?? kind;
}

export function kindsLabel(kind: ContentKind): string {
  return KIND_LABELS[kind]?.many ?? kind;
}

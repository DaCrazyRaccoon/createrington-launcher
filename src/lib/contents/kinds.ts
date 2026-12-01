import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import type { ContentKind } from "../generated/ContentKind";
import type { PackFolder } from "../generated/PackFolder";

interface KindLabels {
  one: MessageDescriptor;
  many: MessageDescriptor;
}

const KIND_LABELS: Partial<Record<ContentKind, KindLabels>> = {
  mod: { one: msg`Mod`, many: msg`Mods` },
  resourcepack: { one: msg`Resource pack`, many: msg`Resource packs` },
  shader: { one: msg`Shader`, many: msg`Shaders` },
  modpack: { one: msg`Modpack`, many: msg`Modpacks` },
};

export const KIND_OF_FOLDER: Record<PackFolder, ContentKind> = {
  mods: "mod",
  resourcepacks: "resourcepack",
  shaderpacks: "shader",
};

export const PACK_FOLDERS = Object.keys(KIND_OF_FOLDER) as PackFolder[];

export function kindLabel(kind: ContentKind): string {
  const labels = KIND_LABELS[kind];
  return labels ? i18n._(labels.one) : kind;
}

export function kindsLabel(kind: ContentKind): string {
  const labels = KIND_LABELS[kind];
  return labels ? i18n._(labels.many) : kind;
}

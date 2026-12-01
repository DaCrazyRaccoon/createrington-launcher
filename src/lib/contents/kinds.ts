import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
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

export function kindsOnSiteLabel(
  kind: ContentKind,
  site: string,
  target: string | null,
): string {
  if (target) {
    switch (kind) {
      case "mod":
        return t`Mods on ${site} for ${target}`;
      case "resourcepack":
        return t`Resource packs on ${site} for ${target}`;
      case "shader":
        return t`Shaders on ${site} for ${target}`;
      case "modpack":
        return t`Modpacks on ${site} for ${target}`;
      default:
        return t`${kind} on ${site} for ${target}`;
    }
  }
  switch (kind) {
    case "mod":
      return t`Mods on ${site}`;
    case "resourcepack":
      return t`Resource packs on ${site}`;
    case "shader":
      return t`Shaders on ${site}`;
    case "modpack":
      return t`Modpacks on ${site}`;
    default:
      return t`${kind} on ${site}`;
  }
}

export function kindsSearchLabel(kind: ContentKind): string {
  switch (kind) {
    case "mod":
      return t`Search mods`;
    case "resourcepack":
      return t`Search resource packs`;
    case "shader":
      return t`Search shaders`;
    case "modpack":
      return t`Search modpacks`;
    default:
      return t`Search ${kind}`;
  }
}

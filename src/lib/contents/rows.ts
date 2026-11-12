import type { ContentKind } from "../generated/ContentKind";
import type { ContentPlan } from "../generated/ContentPlan";
import type { ContentRow } from "../generated/ContentRow";
import type { ContentRows } from "../generated/ContentRows";
import type { ContentSite } from "../generated/ContentSite";
import type { PackFolder } from "../generated/PackFolder";
import type { Project } from "../generated/Project";
import type { ProjectSource } from "../generated/ProjectSource";
import { invokeFor, invokeInTurn } from "../instances";
import { siteNamed } from "./sites";

export function getContents(
  instance: string,
  refresh: boolean,
): Promise<ContentRows> {
  return invokeFor<ContentRows>("instance_contents", instance, { refresh });
}

export function switchContent(
  instance: string,
  path: string,
  enabled: boolean,
): Promise<void> {
  return invokeInTurn<void>("content_switch", instance, { path, enabled });
}

export function openContentFolder(
  instance: string,
  folder: PackFolder,
): Promise<void> {
  return invokeFor<void>("content_folder_open", instance, { folder });
}

export function projectKey(project: Pick<Project, "source" | "id">) {
  return `${project.source}:${project.id}`;
}

const DISABLED_SUFFIX = ".disabled";

export function pathKey(path: string): string {
  return path.endsWith(DISABLED_SUFFIX)
    ? path.slice(0, -DISABLED_SUFFIX.length)
    : path;
}

export function replacedFileOf(
  plan: Pick<ContentPlan, "file" | "replaces">,
): string | null {
  if (!plan.replaces) return null;
  const path = pathKey(plan.replaces);
  const name = path.slice(path.lastIndexOf("/") + 1);
  return name === plan.file.fileName ? null : name;
}

export function contentKey(path: string, twins: ReadonlySet<string>): string {
  const key = pathKey(path);
  return twins.has(key) ? path : key;
}

export function twinKeys(items: ContentRow[]): ReadonlySet<string> {
  const seen = new Set<string>();
  const twins = new Set<string>();
  for (const item of items) {
    const key = pathKey(item.path);
    if (seen.has(key)) twins.add(key);
    else seen.add(key);
  }
  return twins;
}

export interface DetailProject {
  source: ProjectSource;
  id: string;
  kind: ContentKind;
  name: string;
  author: string | null;
  summary: string | null;
  iconUrl: string | null;
  url: string | null;
}

export const KIND_OF_FOLDER: Record<PackFolder, ContentKind> = {
  mods: "mod",
  resourcepacks: "resourcepack",
  shaderpacks: "shader",
};

export function detailProjectOf(item: ContentRow): DetailProject | null {
  const source = siteOf(item);
  const id = projectIdOf(item);
  if (!source || id === null) return null;
  return {
    source,
    id,
    kind: KIND_OF_FOLDER[item.folder],
    name: item.title,
    author: item.author,
    summary: item.summary,
    iconUrl: item.iconUrl ?? item.logoUrl,
    url: item.pageUrl,
  };
}

export function siteOf(item: ContentRow): ContentSite | null {
  switch (item.origin.origin) {
    case "pack":
      if (item.origin.projectId !== null) return "curseforge";
      return item.origin.matched ? siteNamed(item.origin.matched.source) : null;
    case "added":
      return item.origin.source;
    case "by-hand":
      return null;
  }
}

function projectIdOf(item: ContentRow): string | null {
  switch (item.origin.origin) {
    case "pack":
      if (item.origin.projectId !== null) return String(item.origin.projectId);
      return item.origin.matched?.projectId ?? null;
    case "added":
      return String(item.origin.projectId);
    case "by-hand":
      return null;
  }
}

export function isCustom(item: ContentRow): boolean {
  return item.origin.origin !== "pack";
}

export function isReplaceable(item: ContentRow): boolean {
  return item.origin.origin !== "pack" || item.origin.fileId !== null;
}

export function displayName(item: ContentRow): string {
  return siteOf(item) ? item.title : item.name;
}

export function matches(item: ContentRow, search: string): boolean {
  const needle = search.trim().toLowerCase();
  if (!needle) return true;
  return [item.title, item.name, item.author ?? ""].some((text) =>
    text.toLowerCase().includes(needle),
  );
}

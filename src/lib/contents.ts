import { invokeFor } from "./instances";

export type ContentFolder = "mods" | "resourcepacks" | "shaderpacks";

export type ContentOrigin =
  | {
      origin: "pack";
      fileId: number;
      projectId: number | null;
      source: string | null;
    }
  | {
      origin: "added";
      source: "curseforge" | "modrinth";
      projectId: number | string;
      fileId?: number;
      versionId?: string;
      addedAt: number;
    }
  | { origin: "by-hand" };

export interface ContentItem {
  folder: ContentFolder;
  kind: "file" | "folder";
  name: string;
  path: string;
  size: number;
  enabled: boolean;
  origin: ContentOrigin;
  title: string;
  version: string | null;
  author: string | null;
  summary: string | null;
  iconUrl: string | null;
  logo: string | null;
  logoUrl: string | null;
  pageUrl: string | null;
}

export interface ContentsAnswer {
  items: ContentItem[];
  stale: boolean;
}

export type ContentSite = "curseforge" | "modrinth";

export interface ContentUpdate {
  source: ContentSite;
  path: string;
  projectId: string;
  installedId: string;
  fileId: string;
  fileName: string;
  version: string | null;
}

export interface ContentUpdates {
  updates: ContentUpdate[];
  stale: boolean;
}

export interface RemovePlan {
  neededBy: string[];
  onlyNeeded: string[];
}

export interface ContentInstalled {
  installed: string[];
  skipped: string[];
}

export function getContents(
  instance: string,
  refresh: boolean,
): Promise<ContentsAnswer> {
  return invokeFor<ContentsAnswer>("instance_contents", instance, { refresh });
}

export function switchContent(
  instance: string,
  path: string,
  enabled: boolean,
): Promise<void> {
  return invokeFor<void>("content_switch", instance, { path, enabled });
}

export function getContentUpdates(
  instance: string,
  refresh: boolean,
): Promise<ContentUpdates> {
  return invokeFor<ContentUpdates>("content_updates", instance, { refresh });
}

export function updateContent(
  instance: string,
  source: ContentSite,
  fileId: string,
): Promise<ContentInstalled> {
  return invokeFor<ContentInstalled>("content_update", instance, {
    source,
    fileId,
  });
}

export function getRemovePlan(
  instance: string,
  path: string,
): Promise<RemovePlan> {
  return invokeFor<RemovePlan>("content_remove_plan", instance, { path });
}

export function removeContent(
  instance: string,
  paths: string[],
): Promise<void> {
  return invokeFor<void>("content_remove", instance, { paths });
}

export function siteOf(item: ContentItem): ContentSite | null {
  switch (item.origin.origin) {
    case "pack":
      return item.origin.projectId === null ? null : "curseforge";
    case "added":
      return item.origin.source;
    case "by-hand":
      return null;
  }
}

export function isCustom(item: ContentItem): boolean {
  return item.origin.origin !== "pack";
}

export function displayName(item: ContentItem): string {
  return siteOf(item) ? item.title : item.name;
}

const NAME_SEPARATORS = /[-_+ ]/;

function withoutExtension(fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  return dot > 0 ? fileName.slice(0, dot) : fileName;
}

export function updateLabel(update: ContentUpdate, installed: string): string {
  if (update.version) return update.version;
  const newer = withoutExtension(update.fileName);
  const older = withoutExtension(installed);
  if (newer === older) return newer;
  let start = 0;
  while (start < newer.length && newer[start] === older[start]) start += 1;
  while (start > 0 && !NAME_SEPARATORS.test(newer[start - 1])) start -= 1;
  let end = 0;
  while (
    end < newer.length - start &&
    end < older.length - start &&
    newer[newer.length - 1 - end] === older[older.length - 1 - end]
  ) {
    end += 1;
  }
  while (end > 0 && !NAME_SEPARATORS.test(newer[newer.length - end])) end -= 1;
  const middle = newer.slice(start, newer.length - end);
  return middle || newer;
}

export function matches(item: ContentItem, search: string): boolean {
  const needle = search.trim().toLowerCase();
  if (!needle) return true;
  return [item.title, item.name, item.author ?? ""].some((text) =>
    text.toLowerCase().includes(needle),
  );
}

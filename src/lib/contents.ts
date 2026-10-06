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

export function getContents(
  instance: string,
  refresh: boolean,
): Promise<ContentsAnswer> {
  return invokeFor<ContentsAnswer>("instance_contents", instance, { refresh });
}

export function matches(item: ContentItem, search: string): boolean {
  const needle = search.trim().toLowerCase();
  if (!needle) return true;
  return [item.title, item.name, item.author ?? ""].some((text) =>
    text.toLowerCase().includes(needle),
  );
}

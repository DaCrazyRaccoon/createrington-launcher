import { open } from "@tauri-apps/plugin-dialog";
import {
  LOADER_LABELS,
  type ContentFile,
  type ContentFilters,
  type ContentProject,
  type ContentSite,
  type ContentVersions,
  type DetailSource,
  type ProjectDetails,
} from "./contents";
import type { ReleaseGame } from "./install";
import { invokeFor, type Instance } from "./instances";
import { invoke } from "./invoke";
import type { Pagination } from "./releases";

export interface PackHit extends ContentProject {
  downloads: number;
  instance: string | null;
}

export interface PackHits {
  projects: PackHit[];
  pagination: Pagination;
}

export interface PackVersion extends ContentFile {
  fits: boolean;
}

export interface PackVersions {
  files: PackVersion[];
  pagination: Pagination;
  held: string | null;
  newest: string | null;
}

export interface PackFilePreview {
  site: ContentSite;
  name: string;
  version: string;
  game: ReleaseGame;
  files: number;
}

const PACK_FILE_EXTENSIONS = ["mrpack", "zip"];

export function searchPacks(
  source: ContentSite,
  text: string,
  filters: ContentFilters,
  page: number,
): Promise<PackHits> {
  return invoke<PackHits>("pack_search", { source, text, filters, page });
}

export function countPacks(
  source: ContentSite,
  text: string,
  filters: ContentFilters,
): Promise<number> {
  return invoke<number>("pack_count", { source, text, filters });
}

export function getPackDetails(
  source: ContentSite,
  projectId: string,
): Promise<ProjectDetails> {
  return invoke<ProjectDetails>("pack_details", { source, projectId });
}

export function getPackVersions(
  source: ContentSite,
  projectId: string,
  page: number,
): Promise<PackVersions> {
  return invoke<PackVersions>("pack_versions", { source, projectId, page });
}

export function getInstancePackVersions(
  instance: string,
  page: number,
): Promise<PackVersions> {
  return invokeFor<PackVersions>("instance_pack_versions", instance, { page });
}

export function newestPack(
  source: ContentSite,
  projectId: string,
  loader: string | null,
  minecraftVersion: string | null,
): Promise<ContentFile> {
  return invoke<ContentFile>("pack_newest", {
    source,
    projectId,
    loader,
    minecraftVersion,
  });
}

export function addPackVersion(
  source: ContentSite,
  versionId: string,
): Promise<Instance> {
  return invoke<Instance>("instance_add_pack_version", { source, versionId });
}

export function peekPackFile(path: string): Promise<PackFilePreview> {
  return invoke<PackFilePreview>("pack_file_peek", { path });
}

export function importPackFile(path: string): Promise<Instance> {
  return invoke<Instance>("instance_import_pack_file", { path });
}

export function getMinecraftVersions(): Promise<string[]> {
  return invoke<string[]>("minecraft_versions");
}

export function choosePackFile(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: "Modpack", extensions: PACK_FILE_EXTENSIONS }],
  });
}

export function isPackFile(path: string): boolean {
  const lower = path.toLowerCase();
  return PACK_FILE_EXTENSIONS.some((extension) =>
    lower.endsWith(`.${extension}`),
  );
}

export function versionsOfPacks(versions: PackVersions): ContentVersions {
  return {
    files: versions.files,
    pagination: versions.pagination,
    target: { minecraftVersion: null, loader: null },
    installed: versions.held,
  };
}

export function packFits(file: ContentFile): boolean {
  return (file as Partial<PackVersion>).fits !== false;
}

export function packVersionLine(file: ContentFile): string {
  const loaders = file.loaders.map((loader) => LOADER_LABELS[loader] ?? loader);
  const parts = [...loaders, ...file.gameVersions];
  return parts.length > 0 ? parts.join(" ") : file.fileName;
}

export function packGameLine(game: ReleaseGame): string {
  const loader = game.loader ? LOADER_LABELS[game.loader] : "Minecraft";
  return `${loader} ${game.minecraftVersion}`;
}

export const detailsOfPacks: DetailSource = {
  details: getPackDetails,
  versions: (site, projectId, page) =>
    getPackVersions(site, projectId, page).then(versionsOfPacks),
};

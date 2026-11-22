import { open } from "@tauri-apps/plugin-dialog";
import {
  LOADER_LABELS,
  type ContentSite,
  type DetailSource,
  type SearchSource,
} from "./contents";
import type { ContentFile } from "./generated/ContentFile";
import type { ContentFilters } from "./generated/ContentFilters";
import type { ContentVersions } from "./generated/ContentVersions";
import type { Instance } from "./generated/Instance";
import type { PackFilePreview } from "./generated/PackFilePreview";
import type { PackHits } from "./generated/PackHits";
import type { PackVersion } from "./generated/PackVersion";
import type { PackVersions } from "./generated/PackVersions";
import type { ProjectDetails } from "./generated/ProjectDetails";
import type { ProjectSource } from "./generated/ProjectSource";
import type { ReleaseGame } from "./generated/ReleaseGame";
import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export type { PackHit } from "./generated/PackHit";
export type { PackFilePreview, PackHits, PackVersion, PackVersions };

const PACK_FILE_EXTENSIONS = ["mrpack", "zip"];

function searchPacks(
  source: ContentSite,
  text: string,
  filters: ContentFilters,
  page: number,
): Promise<PackHits> {
  return invoke<PackHits>("pack_search", { source, text, filters, page });
}

function countPacks(
  source: ContentSite,
  text: string,
  filters: ContentFilters,
): Promise<number> {
  return invoke<number>("pack_count", { source, text, filters });
}

export const searchOfPacks: SearchSource<PackHits> = {
  search: (site, _kind, text, filters, page) =>
    searchPacks(site, text, filters, page),
  count: (site, _kind, text, filters) => countPacks(site, text, filters),
};

export function getPackDetails(
  source: ProjectSource,
  projectId: string,
): Promise<ProjectDetails> {
  return invoke<ProjectDetails>("pack_details", { source, projectId });
}

export function getPackVersions(
  source: ProjectSource,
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

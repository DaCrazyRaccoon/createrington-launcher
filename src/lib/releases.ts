import { invoke } from "@tauri-apps/api/core";

export interface PackChange {
  projectId: number;
  name: string;
  url: string | null;
  iconUrl: string | null;
  label: string;
  previousLabel: string | null;
  disabled: boolean;
}

export interface PackChangelog {
  previousVersion: string | null;
  added: PackChange[];
  updated: PackChange[];
  removed: PackChange[];
  notes: string | null;
}

export interface PackRelease {
  version: string;
  releasedAt: string | null;
  minecraftVersion: string;
  modLoader: { name: string; version: string };
  changelog: PackChangelog;
}

export interface Pagination {
  page: number;
  limit: number;
  total: number;
  totalPages: number;
}

export interface PackReleases {
  releases: PackRelease[];
  pagination: Pagination;
}

export function getPackReleases(
  instance: string,
  page: number,
  limit: number,
): Promise<PackReleases> {
  return invoke<PackReleases>("pack_releases", { instance, page, limit });
}

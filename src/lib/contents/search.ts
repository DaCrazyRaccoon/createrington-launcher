import type { ContentAge } from "../generated/ContentAge";
import type { ContentCategory } from "../generated/ContentCategory";
import type { ContentEnvironment } from "../generated/ContentEnvironment";
import type { ContentFilters } from "../generated/ContentFilters";
import type { ContentHits } from "../generated/ContentHits";
import type { ContentKind } from "../generated/ContentKind";
import type { ContentSite } from "../generated/ContentSite";
import type { ContentSort } from "../generated/ContentSort";
import { invokeFor } from "../instances";
import { invoke } from "../invoke";

export interface Narrowing {
  categories: readonly string[];
  environment: ContentEnvironment | null;
  updatedWithin: ContentAge | null;
  license: string | null;
  openSource: boolean;
  loader: string | null;
  minecraftVersion: string | null;
}

export const NO_NARROWING: Narrowing = {
  categories: [],
  environment: null,
  updatedWithin: null,
  license: null,
  openSource: false,
  loader: null,
  minecraftVersion: null,
};

export const CURSEFORGE_MOST_RESULTS = 10_000;

export const CATEGORIES_MAX = 10;

export const SHORTEST_SEARCH = 2;

export function searchQueryOf(text: string): string {
  const trimmed = text.trim();
  return trimmed.length < SHORTEST_SEARCH ? "" : trimmed;
}

function searchContent(
  instance: string,
  source: ContentSite,
  kind: ContentKind,
  text: string,
  filters: ContentFilters,
  page: number,
): Promise<ContentHits> {
  return invokeFor<ContentHits>("content_search", instance, {
    source,
    kind,
    text,
    filters,
    page,
  });
}

function countContent(
  instance: string,
  source: ContentSite,
  kind: ContentKind,
  text: string,
  filters: ContentFilters,
): Promise<number> {
  return invokeFor<number>("content_count", instance, {
    source,
    kind,
    text,
    filters,
  });
}

export interface SearchSource<Hits> {
  search: (
    site: ContentSite,
    kind: ContentKind,
    text: string,
    filters: ContentFilters,
    page: number,
  ) => Promise<Hits>;
  count: (
    site: ContentSite,
    kind: ContentKind,
    text: string,
    filters: ContentFilters,
  ) => Promise<number>;
}

export function searchOfInstance(instance: string): SearchSource<ContentHits> {
  return {
    search: (site, kind, text, filters, page) =>
      searchContent(instance, site, kind, text, filters, page),
    count: (site, kind, text, filters) =>
      countContent(instance, site, kind, text, filters),
  };
}

export function filtersFor(
  narrowing: Narrowing,
  sort: ContentSort | null,
  site: ContentSite,
  kind: ContentKind,
): ContentFilters {
  const modrinth = site === "modrinth";
  const modpack = kind === "modpack";
  return {
    categories: [...narrowing.categories],
    sort,
    environment: modrinth && kind === "mod" ? narrowing.environment : null,
    updatedWithin: modrinth ? narrowing.updatedWithin : null,
    license: modrinth ? narrowing.license : null,
    openSource: modrinth && narrowing.openSource,
    loader: modpack ? narrowing.loader : null,
    minecraftVersion: modpack ? narrowing.minecraftVersion : null,
  };
}

export function activeFilters(filters: ContentFilters): number {
  return (
    filters.categories.length +
    Number(filters.environment !== null) +
    Number(filters.updatedWithin !== null) +
    Number(filters.license !== null) +
    Number(filters.openSource) +
    Number(filters.loader !== null) +
    Number(filters.minecraftVersion !== null)
  );
}

export function categoryGroups(
  categories: ContentCategory[],
): ContentCategory[][] {
  const groups: ContentCategory[][] = [];
  for (const category of categories) {
    const last = groups[groups.length - 1];
    if (category.parentId === null || !last) groups.push([category]);
    else last.push(category);
  }
  return groups;
}

export function resultCount(total: number, site: ContentSite): string {
  const shown = total.toLocaleString("en-US");
  return site === "curseforge" && total >= CURSEFORGE_MOST_RESULTS
    ? `${shown}+`
    : shown;
}

export function getContentCategories(
  source: ContentSite,
  kind: ContentKind,
): Promise<ContentCategory[]> {
  return invoke<ContentCategory[]>("content_categories", { source, kind });
}

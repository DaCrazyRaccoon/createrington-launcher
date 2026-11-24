import type {
  ContentFile,
  ContentHit,
  ContentHits,
  ContentPlan,
  FiltersOffered,
} from "@/lib/contents";

export const SERVED_FILE: ContentFile = {
  source: "curseforge",
  projectId: "238222",
  id: "5101366",
  fileName: "jei-1.21.1-neoforge-19.21.0.247.jar",
  size: 1_200_000,
  sha1: "a".repeat(40),
  pageUrl: "https://www.curseforge.com/minecraft/mc-mods/jei/files/5101366",
  download: {
    servedBy: "curseforge",
    url: "https://edge.forgecdn.net/jei.jar",
  },
  displayName: "jei-1.21.1-neoforge-19.21.0.247.jar",
  version: "19.21.0.247",
  releaseType: "release",
  publishedAt: null,
  gameVersions: ["1.21.1"],
  loaders: ["neoforge"],
  dependencies: [],
  downloads: null,
  changelog: null,
};

export const BLOCKED_FILE: ContentFile = {
  ...SERVED_FILE,
  download: { servedBy: "manual", url: null },
};

export const TWIN_FILE: ContentFile = {
  ...SERVED_FILE,
  source: "modrinth",
  projectId: "u6dRKJwZ",
  id: "8DKvKj0A",
  pageUrl: "https://modrinth.com/mod/jei/version/8DKvKj0A",
  download: { servedBy: "modrinth", url: "https://cdn.modrinth.com/jei.jar" },
};

export const JEI: ContentHit = {
  installed: null,
  downloads: 1,
  source: "curseforge",
  id: "238222",
  slug: "jei",
  kind: "mod",
  name: "Just Enough Items",
  summary: null,
  author: null,
  iconUrl: null,
  url: "https://www.curseforge.com/minecraft/mc-mods/jei",
};

export const JEI_PLAN: ContentPlan = {
  file: SERVED_FILE,
  project: JEI,
  folder: "mods",
  replaces: null,
  dependencies: [],
  elsewhere: null,
};

export const FILTERS_OFFERED: FiltersOffered = {
  environment: true,
  updatedWithin: true,
  license: true,
  openSource: true,
  loader: false,
  minecraftVersion: false,
  sortWithoutText: "downloads",
  sortWithText: "relevance",
  mostCategories: 10,
  mostResults: null,
};

export const JEI_FOUND: ContentHits = {
  projects: [JEI],
  pagination: { page: 0, limit: 20, total: 1, totalPages: 1 },
  target: { minecraftVersion: "1.21.1", loader: "neoforge" },
  sort: "relevance",
};

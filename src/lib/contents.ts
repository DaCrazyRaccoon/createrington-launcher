import { announced, type DownloadAction, type DownloadItem } from "./downloads";
import { invokeFor, invokeInTurn } from "./instances";
import { invoke } from "./invoke";
import type { Pagination } from "./releases";

export type ContentFolder = "mods" | "resourcepacks" | "shaderpacks";

export type ContentOrigin =
  | {
      origin: "pack";
      fileId: number | null;
      projectId: number | null;
      source: string | null;
      matched?: { source: ContentSite; projectId: string; fileId: string };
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

export type ContentKind = "mod" | "resourcepack" | "shader" | "modpack";

export interface ContentProject {
  source: ContentSite;
  id: string;
  slug: string;
  kind: ContentKind;
  name: string;
  summary: string | null;
  author: string | null;
  iconUrl: string | null;
  url: string;
}

export interface InstalledProject {
  path: string;
  custom: boolean;
}

export interface ContentHit extends ContentProject {
  downloads: number;
  installed: InstalledProject | null;
}

export interface ContentTarget {
  minecraftVersion: string | null;
  loader: string | null;
}

export interface ContentHits {
  projects: ContentHit[];
  pagination: Pagination;
  target: ContentTarget;
}

export type ReleaseType = "release" | "beta" | "alpha" | (string & {});

export interface ContentFile {
  source: ContentSite;
  projectId: string;
  id: string;
  fileName: string;
  size: number;
  pageUrl: string;
  download: { url: string | null };
  displayName: string;
  version: string | null;
  releaseType: ReleaseType;
  publishedAt: string | null;
  gameVersions: string[];
  loaders: string[];
  downloads: number | null;
  changelog: string | null;
}

export interface ProjectLinks {
  source: string | null;
  issues: string | null;
  wiki: string | null;
  discord: string | null;
}

export interface ProjectDetails extends ContentProject {
  description: string | null;
  downloads: number | null;
  followers: number | null;
  categories: string[];
  license: string | null;
  links: ProjectLinks;
  createdAt: string | null;
  updatedAt: string | null;
  gallery: string[];
}

export interface ContentVersions {
  files: ContentFile[];
  pagination: Pagination;
  target: ContentTarget;
  installed: string | null;
}

export type DependencyState =
  | { state: "install"; file: ContentFile }
  | { state: "present"; path: string }
  | { state: "manual"; fileName: string; pageUrl: string }
  | { state: "unfit" };

export type PlannedDependency = {
  projectId: string;
  project: ContentProject | null;
  required: boolean;
} & DependencyState;

export interface ContentPlan {
  file: ContentFile;
  project: ContentProject;
  folder: ContentFolder;
  replaces: string | null;
  dependencies: PlannedDependency[];
  elsewhere: ContentFile | null;
}

export type ContentSort = "relevance" | "downloads" | "newest" | "updated";

export type ContentEnvironment = "client" | "server";

export type ContentAge = "week" | "month" | "quarter" | "year";

export interface Narrowing {
  categories: readonly string[];
  environment: ContentEnvironment | null;
  updatedWithin: ContentAge | null;
  license: string | null;
  openSource: boolean;
  loader: string | null;
  minecraftVersion: string | null;
}

export interface ContentFilters {
  categories: string[];
  sort: ContentSort | null;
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

export interface ContentCategory {
  id: string;
  name: string;
  parentId: string | null;
}

export const CATEGORIES_MAX = 10;

export const SHORTEST_SEARCH = 2;

export function searchQueryOf(text: string): string {
  const trimmed = text.trim();
  return trimmed.length < SHORTEST_SEARCH ? "" : trimmed;
}

export function searchContent(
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

export function countContent(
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

export function planContent(
  instance: string,
  source: ContentSite,
  projectId: string,
): Promise<ContentPlan> {
  return invokeFor<ContentPlan>("content_plan_newest", instance, {
    source,
    projectId,
  });
}

export function planContentFile(
  instance: string,
  source: ContentSite,
  fileId: string,
): Promise<ContentPlan> {
  return invokeFor<ContentPlan>("content_plan", instance, { source, fileId });
}

export function openContentFolder(
  instance: string,
  folder: ContentFolder,
): Promise<void> {
  return invokeFor<void>("content_folder_open", instance, { folder });
}

export function getContentDetails(
  instance: string,
  source: ContentSite,
  projectId: string,
): Promise<ProjectDetails> {
  return invokeFor<ProjectDetails>("content_details", instance, {
    source,
    projectId,
  });
}

export function getContentVersions(
  instance: string,
  source: ContentSite,
  projectId: string,
  page: number,
): Promise<ContentVersions> {
  return invokeFor<ContentVersions>("content_versions", instance, {
    source,
    projectId,
    page,
  });
}

export interface DetailSource {
  details: (site: ContentSite, projectId: string) => Promise<ProjectDetails>;
  versions: (
    site: ContentSite,
    projectId: string,
    page: number,
  ) => Promise<ContentVersions>;
}

export function detailsOfInstance(instance: string): DetailSource {
  return {
    details: (site, projectId) => getContentDetails(instance, site, projectId),
    versions: (site, projectId, page) =>
      getContentVersions(instance, site, projectId, page),
  };
}

export function getContentChangelog(
  source: ContentSite,
  projectId: string,
  fileId: string,
): Promise<string | null> {
  return invoke<string | null>("content_changelog", {
    source,
    projectId,
    fileId,
  });
}

export const RELEASE_TYPE_LABELS: Record<string, string> = {
  release: "Release",
  beta: "Beta",
  alpha: "Alpha",
};

const RELEASE_TYPE_CLASSES: Record<string, string> = {
  release: "border-success/30 bg-success/10 text-success",
  beta: "border-primary/30 bg-primary/15 text-primary",
  alpha: "border-destructive/30 bg-destructive/12 text-destructive",
};
const OTHER_RELEASE_TYPE_CLASSES =
  "border-border bg-muted text-muted-foreground";

export function releaseTypeClasses(type: ReleaseType): string {
  return RELEASE_TYPE_CLASSES[type] ?? OTHER_RELEASE_TYPE_CLASSES;
}

export function releaseTypeLabel(type: ReleaseType): string {
  return (
    RELEASE_TYPE_LABELS[type] ?? type.charAt(0).toUpperCase() + type.slice(1)
  );
}

export function formatDate(iso: string | null): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? null : date.toLocaleDateString();
}

export function fileVersion(
  file: ContentFile,
  projectName: string,
  target: ContentTarget | null,
): string {
  const numbered = file.version
    ? (versionFromWords(file.version, projectName, target) ?? file.version)
    : null;
  return (
    numbered ??
    versionFromName(file.fileName, projectName, target) ??
    (file.displayName || withoutExtension(file.fileName))
  );
}

export function installContent(
  instance: string,
  source: ContentSite,
  fileId: string,
  chosen: string[],
  shownAs?: DownloadItem,
): Promise<ContentInstalled> {
  return announced(instance, shownAs, (onTurn) =>
    invokeInTurn<ContentInstalled>(
      "content_install",
      instance,
      { source, fileId, chosen },
      true,
      onTurn,
    ),
  );
}

export const SITE_LABELS: Record<ContentSite, string> = {
  curseforge: "CurseForge",
  modrinth: "Modrinth",
};

export const LOADER_LABELS: Record<string, string> = {
  neoforge: "NeoForge",
  forge: "Forge",
  fabric: "Fabric",
  quilt: "Quilt",
};

export function targetLabel(target: ContentTarget): string {
  const parts: string[] = [];
  if (target.minecraftVersion) {
    parts.push(`Minecraft ${target.minecraftVersion}`);
  }
  if (target.loader) {
    parts.push(LOADER_LABELS[target.loader] ?? target.loader);
  }
  return parts.join(" and ");
}

export function projectKey(project: Pick<ContentProject, "source" | "id">) {
  return `${project.source}:${project.id}`;
}

const compact = new Intl.NumberFormat("en", {
  notation: "compact",
  maximumFractionDigits: 1,
});

export function formatCount(count: number): string {
  return compact.format(count);
}

export function formatSize(bytes: number): string {
  const mb = bytes / 1_000_000;
  if (mb >= 100) return `${Math.round(mb)} MB`;
  if (mb >= 1) return `${mb.toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1000))} KB`;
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

export function twinKeys(items: ContentItem[]): ReadonlySet<string> {
  const seen = new Set<string>();
  const twins = new Set<string>();
  for (const item of items) {
    const key = pathKey(item.path);
    if (seen.has(key)) twins.add(key);
    else seen.add(key);
  }
  return twins;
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
  return invokeInTurn<void>("content_switch", instance, { path, enabled });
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
  shownAs?: DownloadItem,
): Promise<ContentInstalled> {
  return announced(instance, shownAs, (onTurn) =>
    invokeInTurn<ContentInstalled>(
      "content_update",
      instance,
      { source, fileId },
      true,
      onTurn,
    ),
  );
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
  return invokeInTurn<void>("content_remove", instance, { paths });
}

export interface DetailProject {
  source: ContentSite;
  id: string;
  kind: ContentKind;
  name: string;
  author: string | null;
  summary: string | null;
  iconUrl: string | null;
  url: string | null;
}

export const KIND_OF_FOLDER: Record<ContentFolder, ContentKind> = {
  mods: "mod",
  resourcepacks: "resourcepack",
  shaderpacks: "shader",
};

export function detailProjectOf(item: ContentItem): DetailProject | null {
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

export function siteOf(item: ContentItem): ContentSite | null {
  switch (item.origin.origin) {
    case "pack":
      if (item.origin.projectId !== null) return "curseforge";
      return item.origin.matched?.source ?? null;
    case "added":
      return item.origin.source;
    case "by-hand":
      return null;
  }
}

function projectIdOf(item: ContentItem): string | null {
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

export function isCustom(item: ContentItem): boolean {
  return item.origin.origin !== "pack";
}

export function isReplaceable(item: ContentItem): boolean {
  return item.origin.origin !== "pack" || item.origin.fileId !== null;
}

export function displayName(item: ContentItem): string {
  return siteOf(item) ? item.title : item.name;
}

export function updateDownloadOf(
  item: ContentItem,
  fileName: string,
): DownloadItem {
  return {
    kind: KIND_OF_FOLDER[item.folder],
    action: "update",
    name: displayName(item),
    file: fileName,
    iconUrl: item.iconUrl ?? item.logoUrl,
  };
}

export function projectDownloadOf(
  project: ContentProject,
  file: ContentFile,
  action: DownloadAction,
): DownloadItem {
  return {
    kind: project.kind,
    action,
    name: project.name,
    file: file.fileName,
    iconUrl: project.iconUrl,
  };
}

const NAME_SEPARATORS = /[-_+ ]/;

function withoutExtension(fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  return dot > 0 ? fileName.slice(0, dot) : fileName;
}

const WORD_SEPARATORS = /[^a-z0-9]+/i;
const EDGE_SEPARATORS = /^[-_+ .()[\]]+|[-_+ .()[\]]+$/g;
const VERSION_SHAPE = /^[a-z]?\d[\w.+-]*$/i;

function isWordChar(char: string | undefined): boolean {
  return char !== undefined && /[a-z0-9]/i.test(char);
}

function isLower(char: string | undefined): boolean {
  return char !== undefined && char !== char.toUpperCase();
}

function isUpper(char: string | undefined): boolean {
  return char !== undefined && char !== char.toLowerCase();
}

function atWordBoundary(text: string, start: number, end: number): boolean {
  const before = text[start - 1];
  const after = text[end];
  const startsClean =
    !isWordChar(before) || (isLower(before) && isUpper(text[start]));
  const endsClean =
    !isWordChar(after) || (isLower(text[end - 1]) && isUpper(after));
  return startsClean && endsClean;
}

function withoutWord(text: string, word: string): string {
  const lower = text.toLowerCase();
  const needle = word.toLowerCase();
  let from = 0;
  while (from < text.length) {
    const at = lower.indexOf(needle, from);
    if (at === -1) break;
    const end = at + word.length;
    if (atWordBoundary(text, at, end)) {
      return `${text.slice(0, at)} ${text.slice(end)}`;
    }
    from = at + 1;
  }
  return text;
}

function versionFromName(
  fileName: string,
  title: string,
  target: ContentTarget | null = null,
): string | null {
  return versionFromWords(withoutExtension(fileName), title, target);
}

function versionFromWords(
  name: string,
  title: string,
  target: ContentTarget | null,
): string | null {
  let rest = name;
  const words = title.split(WORD_SEPARATORS).filter((word) => word.length >= 2);
  for (const word of words) rest = withoutWord(rest, word);
  const plain = rest.trim().replace(EDGE_SEPARATORS, "");
  if (VERSION_SHAPE.test(plain)) return plain;
  const noise = Object.keys(LOADER_LABELS);
  if (target?.minecraftVersion) {
    noise.push(`mc${target.minecraftVersion}`, target.minecraftVersion);
  }
  for (const word of noise) rest = withoutWord(rest, word);
  const version = rest.trim().replace(EDGE_SEPARATORS, "");
  return VERSION_SHAPE.test(version) ? version : null;
}

export function versionOf(item: ContentItem): string | null {
  if (item.version) return item.version;
  if (!siteOf(item)) return null;
  return versionFromName(item.name, item.title);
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

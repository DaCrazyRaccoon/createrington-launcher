import type { ContentFile } from "../generated/ContentFile";
import type { ContentRow } from "../generated/ContentRow";
import type { ContentTarget } from "../generated/ContentTarget";
import type { ContentUpdateRow } from "../generated/ContentUpdateRow";
import type { ReleaseLevel } from "../generated/ReleaseLevel";
import type { ReleaseType } from "../generated/ReleaseType";
import { siteOf } from "./rows";

export const RELEASE_TYPE_LABELS: Record<string, string> = {
  release: "Release",
  beta: "Beta",
  alpha: "Alpha",
};

export type ReleaseTypeTone = "success" | "primary" | "destructive" | "neutral";

const RELEASE_TYPE_TONES: Record<string, ReleaseTypeTone> = {
  release: "success",
  beta: "primary",
  alpha: "destructive",
};

export function releaseTypeTone(type: ReleaseType): ReleaseTypeTone {
  return RELEASE_TYPE_TONES[type] ?? "neutral";
}

export function releaseTypeLabel(type: ReleaseType): string {
  return (
    RELEASE_TYPE_LABELS[type] ?? type.charAt(0).toUpperCase() + type.slice(1)
  );
}

const ADMITTED: Record<ReleaseLevel, ReleaseType[]> = {
  release: ["release"],
  beta: ["release", "beta"],
  alpha: ["release", "beta", "alpha"],
};

export function admits(level: ReleaseLevel, type: ReleaseType): boolean {
  return level === "alpha" || ADMITTED[level].includes(type);
}

export function newestOf(
  files: ContentFile[],
  installed: string | null,
  fits: (file: ContentFile) => boolean,
  releases: ReleaseLevel,
): ContentFile | null {
  const installedAt = files.findIndex((file) => file.id === installed);
  const ahead = installedAt >= 0 ? files.slice(0, installedAt) : files;
  const newer = ahead.find(
    (file) => fits(file) && admits(releases, file.releaseType),
  );
  if (newer) return newer;
  if (installedAt >= 0) return files[installedAt];
  return files.find(fits) ?? null;
}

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

function isAtWordBoundary(text: string, start: number, end: number): boolean {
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
    if (isAtWordBoundary(text, at, end)) {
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

export function versionOf(item: ContentRow): string | null {
  if (item.version) return item.version;
  if (!siteOf(item)) return null;
  return versionFromName(item.name, item.title);
}

export function updateLabel(
  update: ContentUpdateRow,
  installed: string,
): string {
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

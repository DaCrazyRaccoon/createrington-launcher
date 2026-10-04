import type { PackChange, PackChangelog, PackRelease } from "./releases";

export type ChangeKind = "added" | "updated" | "removed";

const SWITCH_LABELS = ["Enabled", "Disabled"];

const LOADER_NAMES: Record<string, string> = {
  forge: "Forge",
  neoforge: "NeoForge",
  fabric: "Fabric",
  quilt: "Quilt",
};

const LABEL_SEPARATORS = ["-", "_", "+", " "];

export function loaderLabel(loader: PackRelease["modLoader"]): string {
  const name = LOADER_NAMES[loader.name.toLowerCase()] ?? loader.name;
  return `${name} ${loader.version}`;
}

export function changedPart(previous: string, next: string): [string, string] {
  let shared = 0;
  while (
    shared < previous.length &&
    shared < next.length &&
    previous[shared] === next[shared]
  ) {
    shared += 1;
  }
  const start =
    shared === 0
      ? 0
      : 1 +
        Math.max(
          ...LABEL_SEPARATORS.map((mark) =>
            previous.lastIndexOf(mark, shared - 1),
          ),
        );
  if (start === 0 || start >= previous.length || start >= next.length) {
    return [previous, next];
  }
  return [previous.slice(start), next.slice(start)];
}

export function isSwitchOnly(change: PackChange): boolean {
  return (
    change.previousLabel !== null &&
    SWITCH_LABELS.includes(change.label) &&
    SWITCH_LABELS.includes(change.previousLabel)
  );
}

export function hasChanges(changelog: PackChangelog): boolean {
  return (
    changelog.added.length > 0 ||
    changelog.updated.length > 0 ||
    changelog.removed.length > 0
  );
}

export function releaseDate(releasedAt: string | null): Date | null {
  if (!releasedAt) return null;
  const date = new Date(releasedAt);
  return Number.isNaN(date.getTime()) ? null : date;
}

import type { FoundInstance } from "./generated/FoundInstance";
import type { ImportHolding } from "./generated/ImportHolding";
import type { ImportKind } from "./generated/ImportKind";
import type { ImportSize } from "./generated/ImportSize";
import type { ImportStarted } from "./generated/ImportStarted";
import type { LauncherScan } from "./generated/LauncherScan";
import type { OtherLauncher } from "./generated/OtherLauncher";
import { LOADER_LABELS } from "./contents";
import { invokeInTurn } from "./instances";
import { invoke } from "./invoke";
import { sizeLabel } from "./saves";

export type {
  FoundInstance,
  ImportHolding,
  ImportKind,
  ImportSize,
  ImportStarted,
  LauncherScan,
  OtherLauncher,
};

export const OTHER_LAUNCHERS: { id: OtherLauncher; label: string }[] = [
  { id: "curseforge", label: "CurseForge app" },
  { id: "modrinth", label: "Modrinth App" },
  { id: "prism", label: "Prism Launcher" },
];

const IN_LAUNCHER: Record<OtherLauncher, string> = {
  curseforge: "the CurseForge app",
  modrinth: "the Modrinth App",
  prism: "Prism Launcher",
};

const SITE_NAMES: Record<string, string> = {
  curseforge: "CurseForge",
  modrinth: "Modrinth",
};

export const KIND_LABELS: Record<ImportKind, string> = {
  worlds: "Worlds",
  options: "Options and keybinds",
  servers: "Server list",
  screenshots: "Screenshots",
  packs: "Resource packs and shader packs",
  maps: "Map data and waypoints",
  configs: "Mod configs",
  schematics: "Schematics",
  kubejs: "KubeJS scripts",
  mods: "Added mods",
  memory: "Memory",
  other: "Other files",
};

const UNTICKED: ImportKind[] = ["other"];
const MB_PER_GB = 1024;
const MS_PER_SECOND = 1000;
const MS_PER_DAY = 86_400_000;
const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };
const DAY_AND_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };

export function scanLauncher(launcher: OtherLauncher): Promise<LauncherScan> {
  return invoke<LauncherScan>("import_scan", { launcher });
}

export function getHoldings(found: FoundInstance): Promise<ImportHolding[]> {
  return invoke<ImportHolding[]>("import_holdings", {
    launcher: found.launcher,
    folder: found.folder,
  });
}

export function getImportSizes(found: FoundInstance): Promise<ImportSize[]> {
  return invoke<ImportSize[]>("import_sizes", {
    launcher: found.launcher,
    folder: found.folder,
  });
}

export function startImport(
  found: FoundInstance,
  kinds: ImportKind[],
): Promise<ImportStarted> {
  return invoke<ImportStarted>("import_start", {
    launcher: found.launcher,
    folder: found.folder,
    kinds,
  });
}

export function carryImport(instance: string): Promise<void> {
  return invokeInTurn<void>("import_carry", instance);
}

export function isPresent(holding: ImportHolding): boolean {
  return holding.kind === "memory"
    ? holding.count !== null
    : holding.entries.length > 0;
}

export function tickedAtFirst(holdings: ImportHolding[]): Set<ImportKind> {
  return new Set(
    holdings
      .filter((holding) => isPresent(holding))
      .filter((holding) => holding.kind !== "mods" || holding.count !== null)
      .map((holding) => holding.kind)
      .filter((kind) => !UNTICKED.includes(kind)),
  );
}

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

function namesLine(names: string[], count: number): string {
  const more = count - names.length;
  const shown = names.join(", ");
  return more > 0 ? `${shown} and ${more} more` : shown;
}

export function holdingLine(
  holding: ImportHolding,
  launcher: OtherLauncher,
): string {
  if (!isPresent(holding)) {
    if (holding.kind === "memory") return `Not set in ${IN_LAUNCHER[launcher]}`;
    if (holding.kind === "mods")
      return `None added in ${IN_LAUNCHER[launcher]}`;
    return "None";
  }
  const count = holding.count ?? 0;
  switch (holding.kind) {
    case "worlds":
      return namesLine(holding.names, count);
    case "screenshots":
      return plural(count, "picture", "pictures");
    case "packs":
      return `${plural(count, "resource pack", "resource packs")}, ${plural(holding.second, "shader pack", "shader packs")}`;
    case "schematics":
      return plural(count, "file", "files");
    case "mods":
      if (holding.count === null) return "The ones the modpack does not ship";
      return holding.off > 0
        ? `Mods you added, ${holding.off} switched off`
        : "Mods you added";
    case "memory":
      return `${Number((count / MB_PER_GB).toFixed(1))} GB of memory`;
    case "other":
    case "maps":
      return namesLine(holding.names, holding.entries.length);
    default:
      return holding.entries.join(", ");
  }
}

export function holdingAmount(
  holding: ImportHolding,
  sizes: ImportSize[] | null,
): string | null {
  if (!isPresent(holding) || holding.kind === "memory") return "";
  if (holding.kind === "mods") {
    return holding.count === null ? "" : plural(holding.count, "mod", "mods");
  }
  if (sizes === null) return null;
  const size = sizes.find((one) => one.kind === holding.kind);
  return size && size.bytes > 0 ? sizeLabel(size.bytes) : "";
}

export function copiedBytes(
  sizes: ImportSize[] | null,
  ticked: Set<ImportKind>,
): number | null {
  if (sizes === null) return null;
  return sizes
    .filter((size) => ticked.has(size.kind))
    .reduce((total, size) => total + size.bytes, 0);
}

function loaderLine(loader: string | null): string {
  if (!loader) return "Minecraft";
  const [kind, ...version] = loader.split("-");
  const name = LOADER_LABELS[kind] ?? kind;
  return version.length > 0 ? `${name} ${version.join("-")}` : name;
}

export function gameLine(found: FoundInstance): string {
  const loader = found.loader?.split("-")[0];
  const name = loader ? (LOADER_LABELS[loader] ?? loader) : "Minecraft";
  return `${name} ${found.minecraftVersion}`;
}

export function fullGameLine(found: FoundInstance): string {
  const loader = loaderLine(found.loader);
  return found.loader
    ? `${loader} · Minecraft ${found.minecraftVersion}`
    : `Minecraft ${found.minecraftVersion}`;
}

export function packLine(found: FoundInstance): string {
  const pack = found.pack;
  if (!pack) {
    return found.createrington ? "Createrington modpack" : "No linked modpack";
  }
  const name = pack.name ?? `${SITE_NAMES[pack.site] ?? pack.site} modpack`;
  return pack.version ? `${name} ${pack.version}` : name;
}

export function installsModpack(found: FoundInstance): boolean {
  return found.createrington === null && found.pack !== null;
}

export function becomesLine(found: FoundInstance, installs: boolean): string {
  const unchanged = `Nothing in ${IN_LAUNCHER[found.launcher]} changes.`;
  if (found.createrington) {
    const into = installs
      ? "The launcher installs it and copies what you tick into your Createrington instance."
      : "What you tick is copied into your Createrington instance.";
    return `This is the Createrington modpack. ${into} ${unchanged}`;
  }
  const pack = found.pack;
  if (pack) {
    const site = SITE_NAMES[pack.site] ?? pack.site;
    return `The launcher installs ${packLine(found)} from ${site} as a new instance and copies what you tick into it. ${unchanged}`;
  }
  const game = found.loader
    ? `${loaderLine(found.loader)} for Minecraft ${found.minecraftVersion}`
    : `Minecraft ${found.minecraftVersion}`;
  return `No modpack is linked to it, so the launcher makes a custom instance with ${game} and copies what you tick into it. ${unchanged}`;
}

export function summaryLine(
  bytes: number | null,
  ticked: number,
  copiesOnly: boolean,
): string {
  if (ticked === 0) {
    return copiesOnly ? "Nothing to copy" : "Installs the modpack only";
  }
  const copies = bytes === null ? "what you tick" : sizeLabel(bytes);
  return copiesOnly
    ? `Copies ${copies}`
    : `Installs the modpack, then copies ${copies}`;
}

function dayOf(date: Date): number {
  return new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
  ).getTime();
}

export function lastPlayedLabel(seconds: number | null, now: Date): string {
  if (seconds === null) return "Never played";
  const at = new Date(seconds * MS_PER_SECOND);
  const days = Math.round((dayOf(now) - dayOf(at)) / MS_PER_DAY);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  const format = at.getFullYear() === now.getFullYear() ? DAY : DAY_AND_YEAR;
  return at.toLocaleDateString(undefined, format);
}

export function worldsLine(count: number): string {
  return count === 0 ? "No worlds" : plural(count, "world", "worlds");
}

export function foundMatches(found: FoundInstance, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  if (!wanted) return true;
  return (
    found.name.toLowerCase().includes(wanted) ||
    packLine(found).toLowerCase().includes(wanted)
  );
}

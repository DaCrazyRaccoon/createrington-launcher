import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import { dayLabel, sizeLabel, textMatches } from "./format";
import type { FoundInstance } from "./generated/FoundInstance";
import type { ImportHolding } from "./generated/ImportHolding";
import type { ImportKind } from "./generated/ImportKind";
import type { ImportSize } from "./generated/ImportSize";
import type { ImportStarted } from "./generated/ImportStarted";
import type { LauncherScan } from "./generated/LauncherScan";
import type { OtherLauncher } from "./generated/OtherLauncher";
import { invokeInTurn } from "./instances";
import { invoke } from "./invoke";
import { loaderLine, loaderPartsOf, type Game } from "./loaders";
import { gigabytes } from "./memory";

export type {
  FoundInstance,
  ImportHolding,
  ImportKind,
  ImportSize,
  ImportStarted,
  LauncherScan,
  OtherLauncher,
};

export const OTHER_LAUNCHERS: {
  id: OtherLauncher;
  label: MessageDescriptor;
}[] = [
  { id: "curseforge", label: msg`CurseForge app` },
  {
    id: "modrinth",
    label: msg({ message: "Modrinth App", comment: "Name of a launcher" }),
  },
  {
    id: "prism",
    label: msg({ message: "Prism Launcher", comment: "Name of a launcher" }),
  },
];

const SITE_NAMES: Record<string, string> = {
  curseforge: "CurseForge",
  modrinth: "Modrinth",
};

export const IMPORT_KIND_LABELS: Record<ImportKind, MessageDescriptor> = {
  worlds: msg`Worlds`,
  options: msg`Options and keybinds`,
  servers: msg`Server list`,
  screenshots: msg`Screenshots`,
  packs: msg`Resource packs and shaders`,
  maps: msg`Map data and waypoints`,
  configs: msg`Mod configs`,
  schematics: msg`Schematics`,
  kubejs: msg`KubeJS scripts`,
  mods: msg`Added mods`,
  memory: msg`Memory`,
  other: msg`Other files`,
};

export const REPLACE_NOTE = msg`Replacing removes the old instance with its worlds, settings and screenshots after the import.`;

const UNTICKED: ImportKind[] = ["other"];
const MS_PER_SECOND = 1000;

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
  replaces: string | null,
): Promise<ImportStarted> {
  return invoke<ImportStarted>("import_start", {
    launcher: found.launcher,
    folder: found.folder,
    kinds,
    replaces,
  });
}

export function carryImport(instance: string): Promise<void> {
  return invokeInTurn<void>("import_carry", instance);
}

export function isPresent(holding: ImportHolding): boolean {
  return holding.memoryMb !== null || holding.entries.length > 0;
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

function listOf(names: string[]): string {
  return new Intl.ListFormat(i18n.locale, { type: "unit" }).format(names);
}

function namesLine(names: string[], count: number): string {
  const shown = listOf(names);
  const more = count - names.length;
  if (more <= 0) return shown;
  return plural(more, {
    one: `${shown} and # more`,
    other: `${shown} and # more`,
  });
}

function packsLine(resourcePacks: number, shaders: number): string {
  return t`${plural(resourcePacks, {
    one: "# resource pack",
    other: "# resource packs",
  })}, ${plural(shaders, { one: "# shader", other: "# shaders" })}`;
}

function addedModsLine(off: number): string {
  if (off === 0) return t`Added by you`;
  return plural(off, {
    one: "Added by you, # disabled",
    other: "Added by you, # disabled",
  });
}

export function holdingLine(holding: ImportHolding): string {
  if (!isPresent(holding)) {
    return holding.kind === "memory"
      ? t({ message: "Not set", comment: "No memory setting to import" })
      : t({ message: "None", comment: "Nothing of this kind to import" });
  }
  const count = holding.count ?? 0;
  switch (holding.kind) {
    case "worlds":
      return namesLine(holding.names, count);
    case "screenshots":
      return plural(count, { one: "# picture", other: "# pictures" });
    case "packs":
      return packsLine(count, holding.second);
    case "schematics":
      return plural(count, { one: "# file", other: "# files" });
    case "mods":
      if (holding.count === null) return t`Not in the modpack`;
      return addedModsLine(holding.off);
    case "memory":
      return gigabytes(holding.memoryMb ?? 0);
    case "other":
    case "maps":
      return namesLine(holding.names, holding.entries.length);
    default:
      return listOf(holding.entries);
  }
}

export function holdingAmount(
  holding: ImportHolding,
  sizes: ImportSize[] | null,
): string | null {
  if (!isPresent(holding) || holding.kind === "memory") return "";
  if (holding.kind === "mods") {
    return holding.count === null
      ? ""
      : plural(holding.count, { one: "# mod", other: "# mods" });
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

export function gameOfFound(found: FoundInstance): Game {
  const loader = found.loader ? loaderPartsOf(found.loader) : null;
  return {
    minecraftVersion: found.minecraftVersion,
    loader: loader?.name ?? null,
    loaderVersion: loader?.version ?? null,
  };
}

export function packLine(found: FoundInstance): string {
  const pack = found.pack;
  if (!pack) return t`No linked modpack`;
  const version = pack.version;
  if (pack.name !== null) {
    return version ? `${pack.name} ${version}` : pack.name;
  }
  const site = SITE_NAMES[pack.site] ?? pack.site;
  return version ? t`${site} modpack ${version}` : t`${site} modpack`;
}

function nothingChangesIn(launcher: OtherLauncher): string {
  switch (launcher) {
    case "curseforge":
      return t`Nothing changes in the CurseForge app.`;
    case "modrinth":
      return t`Nothing changes in the Modrinth App.`;
    case "prism":
      return t`Nothing changes in Prism Launcher.`;
  }
}

function becomesSentence(found: FoundInstance): string {
  const pack = found.pack;
  if (pack) {
    const site = SITE_NAMES[pack.site] ?? pack.site;
    const modpack = packLine(found);
    return t`Installs ${modpack} from ${site} as a new instance and copies what you select.`;
  }
  const minecraftVersion = found.minecraftVersion;
  const { loader, loaderVersion } = gameOfFound(found);
  if (!loader) {
    return t`Creates a custom instance with Minecraft ${minecraftVersion} and copies what you select.`;
  }
  const loaderWithVersion = loaderLine(loader, loaderVersion);
  return t`Creates a custom instance with ${loaderWithVersion} for Minecraft ${minecraftVersion} and copies what you select.`;
}

export function becomesLine(found: FoundInstance): string {
  const becomes = becomesSentence(found);
  const unchanged = nothingChangesIn(found.launcher);
  return t`${becomes} ${unchanged}`;
}

export function existingLine(found: FoundInstance): string {
  const [only] = found.existing;
  if (found.existing.length === 1 && only) {
    const name = only.name;
    return t`${name} is already in your library. Import a new copy or replace it?`;
  }
  const instances = found.existing.length;
  return plural(instances, {
    one: "# instance of this modpack is already in your library. Import a new copy or replace it?",
    other:
      "# instances of this modpack are already in your library. Import a new copy or replace one?",
  });
}

export function summaryLine(
  bytes: number | null,
  ticked: number,
  copiesOnly: boolean,
): string {
  if (ticked === 0) {
    return copiesOnly ? t`Nothing to copy` : t`Installs the modpack only`;
  }
  if (bytes === null) {
    return copiesOnly
      ? t`Copies what you select`
      : t`Installs the modpack and copies what you select`;
  }
  const size = sizeLabel(bytes);
  return copiesOnly
    ? t`Copies ${size}`
    : t`Installs the modpack and copies ${size}`;
}

export function lastPlayedLabel(seconds: number | null, now: Date): string {
  if (seconds === null) return t`Not played yet`;
  return dayLabel(new Date(seconds * MS_PER_SECOND), now);
}

export function worldsLine(count: number): string {
  return plural(count, { 0: "No worlds", one: "# world", other: "# worlds" });
}

export function foundMatches(found: FoundInstance, query: string): boolean {
  return textMatches(query, found.name, packLine(found));
}

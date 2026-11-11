import type { Instance } from "./generated/Instance";
import type { LastView } from "./generated/LastView";
import type { LoaderKind } from "./generated/LoaderKind";
import type { Opening } from "./generated/Opening";
import type { PackAction } from "./generated/PackAction";
import type { ReleaseGame } from "./generated/ReleaseGame";
import { refreshed } from "./instances";
import { invoke } from "./invoke";

export type { LastView };

export type StatusTone = "ready" | "missing" | "busy";

export type LibrarySort = "recent" | "name";

export interface StartView {
  instance: Instance;
  library: boolean;
}

const LIBRARY: Opening = { last: { kind: "library" }, library: true };
const MS_PER_SECOND = 1000;

export const LOADER_NAMES: Record<LoaderKind, string> = {
  neoforge: "NeoForge",
  forge: "Forge",
  fabric: "Fabric",
  quilt: "Quilt",
};

export function getOpening(): Promise<Opening> {
  return invoke<Opening>("view_opening_get").catch(() => LIBRARY);
}

export function setLastView(view: LastView): Promise<void> {
  return invoke<void>("view_last_set", { view });
}

export function getRunningGame(): Promise<string | null> {
  return invoke<string | null>("game_running");
}

export function getLastPlayed(): Promise<Record<string, number>> {
  return invoke<Record<string, number>>("game_last_played");
}

export function newestPlays(
  known: Record<string, number>,
  listed: Record<string, number>,
): Record<string, number> {
  const newest = { ...known };
  for (const [id, at] of Object.entries(listed)) {
    newest[id] = Math.max(newest[id] ?? 0, at);
  }
  return newest;
}

export function withPlayStart(
  known: Record<string, number>,
  id: string,
  nowMs: number,
): Record<string, number> {
  return newestPlays(known, { [id]: Math.floor(nowMs / MS_PER_SECOND) });
}

export function startView(
  instances: Instance[],
  { last, library }: Opening,
): StartView | null {
  const first = byName(instances)[0];
  if (!first) return null;
  const opened =
    last.kind === "instance"
      ? instances.find((instance) => instance.id === last.id)
      : undefined;
  return opened
    ? { instance: opened, library }
    : { instance: first, library: true };
}

export function shownAfter(
  shown: Instance | null,
  listed: Instance[],
): Instance | null {
  const still = listed.some((instance) => instance.id === shown?.id);
  return still ? refreshed(shown, listed) : (byName(listed)[0] ?? null);
}

export function byName<T extends { name: string }>(items: T[]): T[] {
  return [...items].sort((one, other) =>
    one.name.localeCompare(other.name, undefined, { sensitivity: "base" }),
  );
}

export function byRecentPlay<
  T extends { name: string; lastPlayed: number | null },
>(items: T[]): T[] {
  return byName(items).sort(
    (one, other) => (other.lastPlayed ?? -1) - (one.lastPlayed ?? -1),
  );
}

export function sorted<T extends { name: string; lastPlayed: number | null }>(
  items: T[],
  sort: LibrarySort,
): T[] {
  return sort === "recent" ? byRecentPlay(items) : byName(items);
}

export function gameLine(game: ReleaseGame | null): string | null {
  if (!game) return null;
  const loader = game.loader ? LOADER_NAMES[game.loader] : "Minecraft";
  return `${loader} ${game.minecraftVersion}`;
}

export function statusTone(
  action: PackAction,
  busy: boolean,
  behind = false,
): StatusTone {
  if (busy || action === "update" || behind) return "busy";
  if (action === "install") return "missing";
  return "ready";
}

export function nameMatches(name: string, search: string): boolean {
  const wanted = search.trim().toLocaleLowerCase();
  return wanted === "" || name.toLocaleLowerCase().includes(wanted);
}

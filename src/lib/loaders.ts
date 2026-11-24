import type { LoaderKind } from "./generated/LoaderKind";

export interface Game {
  minecraftVersion: string;
  loader: string | null;
  loaderVersion: string | null;
}

export interface LoaderParts {
  name: string;
  version: string | null;
}

export const LOADER_NAMES: Record<LoaderKind, string> = {
  neoforge: "NeoForge",
  forge: "Forge",
  fabric: "Fabric",
  quilt: "Quilt",
};

export const LOADER_KINDS = Object.keys(LOADER_NAMES) as LoaderKind[];

export function loaderNamed(name: string): LoaderKind | null {
  const wanted = name.toLowerCase();
  return LOADER_KINDS.find((kind) => kind === wanted) ?? null;
}

export function loaderName(loader: string): string {
  const kind = loaderNamed(loader);
  return kind ? LOADER_NAMES[kind] : loader;
}

export function loaderPartsOf(id: string): LoaderParts {
  const [name, ...version] = id.split("-");
  return { name, version: version.length > 0 ? version.join("-") : null };
}

export function loaderLine(loader: string, version: string | null): string {
  const name = loaderName(loader);
  return version ? `${name} ${version}` : name;
}

export function gameLine(game: Game): string;
export function gameLine(game: Game | null): string | null;
export function gameLine(game: Game | null): string | null {
  if (!game) return null;
  const loader = game.loader ? loaderName(game.loader) : "Minecraft";
  return `${loader} ${game.minecraftVersion}`;
}

export function gameDetails(game: Game): string;
export function gameDetails(game: Game | null): string | null;
export function gameDetails(game: Game | null): string | null {
  if (!game) return null;
  const minecraft = `Minecraft ${game.minecraftVersion}`;
  if (!game.loader) return minecraft;
  return `${loaderLine(game.loader, game.loaderVersion)} · ${minecraft}`;
}

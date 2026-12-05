import { t } from "@lingui/core/macro";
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
  return version ? t`${name} ${version}` : name;
}

export function gameLine(game: Game): string;
export function gameLine(game: Game | null): string | null;
export function gameLine(game: Game | null): string | null {
  if (!game) return null;
  const minecraftVersion = game.minecraftVersion;
  if (!game.loader) return t`Minecraft ${minecraftVersion}`;
  const loader = loaderName(game.loader);
  return t({
    message: `${loader} ${minecraftVersion}`,
    comment: "A loader and the Minecraft version it runs on: NeoForge 1.21.1",
  });
}

export function gameDetails(game: Game): string;
export function gameDetails(game: Game | null): string | null;
export function gameDetails(game: Game | null): string | null {
  if (!game) return null;
  const minecraftVersion = game.minecraftVersion;
  if (!game.loader) return t`Minecraft ${minecraftVersion}`;
  const loader = loaderName(game.loader);
  const loaderVersion = game.loaderVersion;
  return loaderVersion
    ? t`${loader} ${loaderVersion} · Minecraft ${minecraftVersion}`
    : t`${loader} · Minecraft ${minecraftVersion}`;
}

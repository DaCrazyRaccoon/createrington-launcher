import { LOADER_LABELS } from "./contents";
import type { LoaderKind } from "./install";
import type { Instance } from "./instances";
import { invoke } from "./invoke";

export interface LoaderVersion {
  version: string;
  stable: boolean;
}

export interface LoaderChoice {
  kind: LoaderKind;
  version: string;
}

export const LOADER_KINDS: LoaderKind[] = [
  "neoforge",
  "forge",
  "fabric",
  "quilt",
];

export function getLoaderVersions(
  loader: LoaderKind,
  minecraftVersion: string,
): Promise<LoaderVersion[]> {
  return invoke<LoaderVersion[]>("loader_versions", {
    loader,
    minecraftVersion,
  });
}

export function createCustomInstance(
  name: string,
  minecraftVersion: string,
  loader: LoaderChoice | null,
): Promise<Instance> {
  return invoke<Instance>("instance_create_custom", {
    name,
    minecraftVersion,
    loader: loader ? loaderId(loader) : null,
  });
}

export function loaderId(loader: LoaderChoice): string {
  return `${loader.kind}-${loader.version}`;
}

export function customGameName(
  minecraftVersion: string,
  loader: LoaderChoice | null,
): string {
  const game = `Minecraft ${minecraftVersion}`;
  if (!loader) return game;
  return `${game} with ${LOADER_LABELS[loader.kind]} ${loader.version}`;
}

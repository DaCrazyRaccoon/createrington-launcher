import { LOADER_LABELS } from "./contents";
import type { Instance } from "./generated/Instance";
import type { LoaderKind } from "./generated/LoaderKind";
import type { LoaderVersion } from "./generated/LoaderVersion";
import { invoke } from "./invoke";

export type { LoaderVersion };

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

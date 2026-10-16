import type { Instance } from "./instances";
import { invoke } from "./invoke";

export interface PackServer {
  id: number;
  name: string;
  identifier: string;
}

export interface OfferedRelease {
  version: string;
  minecraftVersion: string;
  modLoader: { id: string };
}

export interface PackOffer {
  slug: string;
  source: string;
  name: string;
  summary: string | null;
  iconUrl: string | null;
  server: PackServer | null;
  latest: OfferedRelease | null;
}

export function listPacks(): Promise<PackOffer[]> {
  return invoke<PackOffer[]>("packs_list");
}

export function instanceOfPack(slug: string): Promise<Instance> {
  return invoke<Instance>("instance_of_pack", { slug });
}

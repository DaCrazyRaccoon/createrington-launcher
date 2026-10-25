import type { Instance } from "./generated/Instance";
import type { InstanceProject } from "./generated/InstanceProject";
import type { LoaderKind } from "./generated/LoaderKind";
import type { Pack } from "./generated/Pack";
import type { PackOffer } from "./generated/PackOffer";
import type { ReleaseGame } from "./generated/ReleaseGame";
import { packSlug } from "./instances";
import { invoke } from "./invoke";

export type { Pack, PackOffer };

export interface FeaturedPack {
  slug: string;
  name: string;
  summary: string | null;
  iconUrl: string | null;
  project: InstanceProject | null;
  game: ReleaseGame | null;
  instance: Instance | null;
}

const LOADERS: Record<string, LoaderKind> = {
  neoforge: "neoforge",
  forge: "forge",
  fabric: "fabric",
  quilt: "quilt",
};

const OFFERS_FRESH_MS = 10 * 60 * 1000;

let remembered: { at: number; offers: PackOffer[] } | null = null;
let asking: Promise<PackOffer[]> | null = null;
let generation = 0;

export function listPacks(now = Date.now()): Promise<PackOffer[]> {
  if (remembered && now - remembered.at < OFFERS_FRESH_MS) {
    return Promise.resolve(remembered.offers);
  }
  if (asking) return asking;
  const asked = generation;
  const answer: Promise<PackOffer[]> = invoke<PackOffer[]>("packs_list")
    .then((offers) => {
      if (asked === generation) remembered = { at: now, offers };
      return offers;
    })
    .finally(() => {
      if (asking === answer) asking = null;
    });
  asking = answer;
  return answer;
}

export function forgetPacks() {
  generation += 1;
  remembered = null;
  asking = null;
}

export function instanceOfPack(pack: FeaturedPack): Promise<Instance> {
  const project = pack.project
    ? {
        name: pack.project.name,
        summary: pack.project.summary,
        iconUrl: pack.project.iconUrl,
        url: pack.project.url,
      }
    : null;
  return invoke<Instance>("instance_of_pack", {
    slug: pack.slug,
    name: pack.name,
    project,
  });
}

export function gameOf(release: Pack | null): ReleaseGame | null {
  if (!release) return null;
  const [name, ...version] = release.modLoader.id.split("-");
  const loader = LOADERS[name.toLowerCase()] ?? null;
  return {
    minecraftVersion: release.minecraftVersion,
    loader,
    loaderVersion: loader && version.length > 0 ? version.join("-") : null,
  };
}

export function featuredOf(
  offers: PackOffer[],
  instances: Instance[],
): FeaturedPack[] {
  return offers.map((offer) => ({
    slug: offer.slug,
    name: offer.name,
    summary: offer.summary,
    iconUrl: offer.iconUrl,
    project: offer.latest?.project ?? null,
    game: gameOf(offer.latest),
    instance:
      instances.find((instance) => packSlug(instance) === offer.slug) ?? null,
  }));
}

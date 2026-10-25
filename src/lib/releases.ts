import type { PackReleases } from "./generated/PackReleases";
import { invokeFor } from "./instances";

export type { PackChange } from "./generated/PackChange";
export type { PackChangelog } from "./generated/PackChangelog";
export type { PackRelease } from "./generated/PackRelease";
export type { Pagination } from "./generated/Pagination";
export type { PackReleases };

export function getPackReleases(
  instance: string,
  page: number,
  limit: number,
): Promise<PackReleases> {
  return invokeFor<PackReleases>("pack_releases", instance, { page, limit });
}

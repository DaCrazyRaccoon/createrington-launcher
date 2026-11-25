import type { ContentVersions } from "../generated/ContentVersions";
import type { ProjectDetails } from "../generated/ProjectDetails";
import type { ProjectSource } from "../generated/ProjectSource";
import { invokeFor } from "../instances";
import { invoke } from "../invoke";

export function getContentDetails(
  instance: string,
  source: ProjectSource,
  projectId: string,
): Promise<ProjectDetails> {
  return invokeFor<ProjectDetails>("content_details", instance, {
    source,
    projectId,
  });
}

export function getContentVersions(
  instance: string,
  source: ProjectSource,
  projectId: string,
  page: number,
): Promise<ContentVersions> {
  return invokeFor<ContentVersions>("content_versions", instance, {
    source,
    projectId,
    page,
  });
}

export interface ListedVersions extends ContentVersions {
  unfit: readonly string[];
}

export interface DetailSource {
  details: (site: ProjectSource, projectId: string) => Promise<ProjectDetails>;
  versions: (
    site: ProjectSource,
    projectId: string,
    page: number,
  ) => Promise<ListedVersions>;
}

const NONE_UNFIT: readonly string[] = [];

export function detailsOfInstance(instance: string): DetailSource {
  return {
    details: (site, projectId) => getContentDetails(instance, site, projectId),
    versions: (site, projectId, page) =>
      getContentVersions(instance, site, projectId, page).then((versions) => ({
        ...versions,
        unfit: NONE_UNFIT,
      })),
  };
}

export function getContentChangelog(
  source: ProjectSource,
  projectId: string,
  fileId: string,
): Promise<string | null> {
  return invoke<string | null>("content_changelog", {
    source,
    projectId,
    fileId,
  });
}

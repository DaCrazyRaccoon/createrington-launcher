import {
  announced,
  downloadKindOf,
  type DownloadAction,
  type DownloadItem,
} from "../downloads";
import type { ContentFile } from "../generated/ContentFile";
import type { ContentInstalled } from "../generated/ContentInstalled";
import type { ContentPlan } from "../generated/ContentPlan";
import type { ContentRow } from "../generated/ContentRow";
import type { ContentUpdateRows } from "../generated/ContentUpdateRows";
import type { Project } from "../generated/Project";
import type { ProjectSource } from "../generated/ProjectSource";
import type { RemovePlan } from "../generated/RemovePlan";
import { invokeFor, invokeInTurn } from "../instances";
import { KIND_OF_FOLDER } from "./kinds";
import { displayName } from "./rows";

export function isManual(file: ContentFile): boolean {
  return file.download.url === null;
}

export function planContent(
  instance: string,
  source: ProjectSource,
  projectId: string,
): Promise<ContentPlan> {
  return invokeFor<ContentPlan>("content_plan_newest", instance, {
    source,
    projectId,
  });
}

export function planContentFile(
  instance: string,
  source: ProjectSource,
  fileId: string,
  sha1: string | null = null,
): Promise<ContentPlan> {
  return invokeFor<ContentPlan>("content_plan", instance, {
    source,
    fileId,
    sha1,
  });
}

export function installContent(
  instance: string,
  source: ProjectSource,
  fileId: string,
  sha1: string | null,
  chosen: string[],
  shownAs?: DownloadItem,
): Promise<ContentInstalled> {
  return announced(instance, shownAs, (onTurn) =>
    invokeInTurn<ContentInstalled>(
      "content_install",
      instance,
      { source, fileId, sha1, chosen },
      true,
      onTurn,
    ),
  );
}

export function getContentUpdates(
  instance: string,
  refresh: boolean,
): Promise<ContentUpdateRows> {
  return invokeFor<ContentUpdateRows>("content_updates", instance, {
    refresh,
  });
}

export function updateContent(
  instance: string,
  source: ProjectSource,
  fileId: string,
  shownAs?: DownloadItem,
): Promise<ContentInstalled> {
  return announced(instance, shownAs, (onTurn) =>
    invokeInTurn<ContentInstalled>(
      "content_update",
      instance,
      { source, fileId },
      true,
      onTurn,
    ),
  );
}

export function getRemovePlan(
  instance: string,
  path: string,
): Promise<RemovePlan> {
  return invokeFor<RemovePlan>("content_remove_plan", instance, { path });
}

export function removeContent(
  instance: string,
  paths: string[],
): Promise<void> {
  return invokeInTurn<void>("content_remove", instance, { paths });
}

export function updateDownloadOf(
  item: ContentRow,
  fileName: string,
): DownloadItem {
  return {
    kind: downloadKindOf(KIND_OF_FOLDER[item.folder]),
    action: "update",
    name: displayName(item),
    file: fileName,
    iconUrl: item.iconUrl ?? item.logoUrl,
  };
}

export function projectDownloadOf(
  project: Project,
  file: ContentFile,
  action: DownloadAction,
): DownloadItem {
  return {
    kind: downloadKindOf(project.kind),
    action,
    name: project.name,
    file: file.fileName,
    iconUrl: project.iconUrl,
  };
}

import { isFailure, type Failure } from "./failure";
import { invoke } from "./invoke";

export type Origin =
  | { source: "createrington"; slug: string }
  | { source: "custom"; minecraftVersion: string; loader: string | null }
  | { source: "modrinth"; projectId: string | null; versionId: string | null }
  | { source: "curseforge"; projectId: string | null; fileId: string | null };

export interface InstanceProject {
  name: string;
  summary: string | null;
  iconUrl: string | null;
  url: string;
}

export interface Instance {
  id: string;
  name: string;
  origin: Origin;
  createdAt: number;
  project: InstanceProject | null;
}

const goneListeners = new Set<(instance: string) => void>();

export function listInstances(): Promise<Instance[]> {
  return invoke<Instance[]>("instances_list");
}

export function packSlug(instance: Instance): string | null {
  return instance.origin.source === "createrington"
    ? instance.origin.slug
    : null;
}

function isSameOrigin(one: Origin, other: Origin): boolean {
  switch (one.source) {
    case "createrington":
      return other.source === "createrington" && one.slug === other.slug;
    case "custom":
      return (
        other.source === "custom" &&
        one.minecraftVersion === other.minecraftVersion &&
        one.loader === other.loader
      );
    case "modrinth":
      return (
        other.source === "modrinth" &&
        one.projectId === other.projectId &&
        one.versionId === other.versionId
      );
    case "curseforge":
      return (
        other.source === "curseforge" &&
        one.projectId === other.projectId &&
        one.fileId === other.fileId
      );
  }
}

function isSameProject(
  one: InstanceProject | null,
  other: InstanceProject | null,
): boolean {
  if (one === null || other === null) return one === other;
  return (
    one.name === other.name &&
    one.summary === other.summary &&
    one.iconUrl === other.iconUrl &&
    one.url === other.url
  );
}

export function refreshed(
  shown: Instance | null,
  listed: Instance[],
): Instance | null {
  const now = listed.find((instance) => instance.id === shown?.id);
  if (!shown || !now) return shown;
  const same =
    now.name === shown.name &&
    isSameOrigin(now.origin, shown.origin) &&
    now.createdAt === shown.createdAt &&
    isSameProject(now.project, shown.project);
  return same ? shown : now;
}

export function onInstanceGone(
  listener: (instance: string) => void,
): () => void {
  goneListeners.add(listener);
  return () => {
    goneListeners.delete(listener);
  };
}

export function invokeFor<T>(
  command: string,
  instance: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return invoke<T>(command, { ...args, instance }).catch((error: unknown) => {
    if (isFailure(error) && error.kind === "unknown-instance") {
      goneListeners.forEach((listener) => listener(instance));
    }
    throw error;
  });
}

export function openInstanceFolder(instance: string): Promise<void> {
  return invokeFor<void>("instance_folder_open", instance);
}

const turns = new Map<string, Promise<void>>();
const stops = new Map<string, number>();

const STOPPED: Failure = {
  kind: "cancelled",
  message: "The install was cancelled.",
};

export function wasDropped(error: unknown): boolean {
  return error === STOPPED;
}

export function isInTurn(instance: string): boolean {
  return turns.has(instance);
}

export function stopWaitingRuns(instance: string) {
  if (turns.has(instance)) stops.set(instance, (stops.get(instance) ?? 0) + 1);
}

export function invokeInTurn<T>(
  command: string,
  instance: string,
  args?: Record<string, unknown>,
  stoppable = false,
  onTurn?: () => void,
): Promise<T> {
  const before = turns.get(instance) ?? Promise.resolve();
  const asked = stops.get(instance) ?? 0;
  const answer = before.then(() => {
    onTurn?.();
    if (stoppable && (stops.get(instance) ?? 0) !== asked) throw STOPPED;
    return invokeFor<T>(command, instance, args);
  });
  const turn = answer.then(
    () => undefined,
    () => undefined,
  );
  turns.set(instance, turn);
  void turn.then(() => {
    if (turns.get(instance) !== turn) return;
    turns.delete(instance);
    stops.delete(instance);
  });
  return answer;
}

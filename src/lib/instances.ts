import { invoke } from "@tauri-apps/api/core";
import { isFailure } from "./failure";

export interface Origin {
  source: "createrington";
}

export interface Instance {
  id: string;
  name: string;
  origin: Origin;
  createdAt: number;
}

const goneListeners = new Set<() => void>();

export function listInstances(): Promise<Instance[]> {
  return invoke<Instance[]>("instances_list");
}

export function onInstanceGone(listener: () => void): () => void {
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
      goneListeners.forEach((listener) => listener());
    }
    throw error;
  });
}

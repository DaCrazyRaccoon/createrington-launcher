import { invoke as invokeCommand } from "@tauri-apps/api/core";
import { hasKind } from "./failure";
import { logCommandFailure } from "./uiLog";

const updateRequiredListeners = new Set<() => void>();

export function onUpdateRequired(listener: () => void): () => void {
  updateRequiredListeners.add(listener);
  return () => {
    updateRequiredListeners.delete(listener);
  };
}

export function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return invokeCommand<T>(command, args).catch((error: unknown) => {
    logCommandFailure(command, error);
    if (hasKind(error, "update-required")) {
      updateRequiredListeners.forEach((listener) => listener());
    }
    throw error;
  });
}

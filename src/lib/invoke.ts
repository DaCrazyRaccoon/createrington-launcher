import { invoke as invokeCommand } from "@tauri-apps/api/core";
import { hasKind } from "./failure";
import { listenerSet } from "./listeners";
import { logCommandFailure } from "./uiLog";

const updateRequiredListeners = listenerSet();

export function onUpdateRequired(listener: () => void): () => void {
  return updateRequiredListeners.add(listener);
}

export function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return invokeCommand<T>(command, args).catch((error: unknown) => {
    logCommandFailure(command, error);
    if (hasKind(error, "update-required")) {
      updateRequiredListeners.tell();
    }
    throw error;
  });
}

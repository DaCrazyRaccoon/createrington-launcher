import { invoke as invokeCommand } from "@tauri-apps/api/core";
import { hasKind } from "./failure";
import { listenerSet } from "./listeners";
import { logCommandFailure } from "./ui-log";

const updateRequiredListeners = listenerSet();

export function onUpdateRequired(listener: () => void): () => void {
  return updateRequiredListeners.add(listener);
}

function watched<T>(command: string, asked: Promise<T>): Promise<T> {
  return asked.catch((error: unknown) => {
    logCommandFailure(command, error);
    if (hasKind(error, "update-required")) {
      updateRequiredListeners.tell();
    }
    throw error;
  });
}

export function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return watched(command, invokeCommand<T>(command, args));
}

export function invokeBytes<T>(
  command: string,
  bytes: Uint8Array,
  headers: Record<string, string>,
): Promise<T> {
  return watched(command, invokeCommand<T>(command, bytes, { headers }));
}

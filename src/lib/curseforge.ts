import { msg } from "@lingui/core/macro";
import type { CurseforgeAccess } from "./generated/CurseforgeAccess";
import type { KeyStatus } from "./generated/KeyStatus";
import { invoke } from "./invoke";
import { listenerSet } from "./listeners";

export type { CurseforgeAccess, KeyStatus };

export const CURSEFORGE_UNAVAILABLE = msg`CurseForge unavailable`;
export const CURSEFORGE_NEEDS_KEY = msg`CurseForge needs an API key. Add yours in Settings.`;

const keyListeners = listenerSet();

function keyChanged(status: KeyStatus): KeyStatus {
  keyListeners.tell();
  return status;
}

export function getCurseforgeKeyStatus(): Promise<KeyStatus> {
  return invoke<KeyStatus>("curseforge_key_status");
}

export function setCurseforgeKey(key: string): Promise<KeyStatus> {
  return invoke<KeyStatus>("curseforge_key_set", { key }).then(keyChanged);
}

export function clearCurseforgeKey(): Promise<KeyStatus> {
  return invoke<KeyStatus>("curseforge_key_clear").then(keyChanged);
}

export function getCurseforgeAccess(): Promise<CurseforgeAccess> {
  return invoke<CurseforgeAccess>("curseforge_access");
}

export function onCurseforgeKeyChange(listener: () => void): () => void {
  return keyListeners.add(listener);
}

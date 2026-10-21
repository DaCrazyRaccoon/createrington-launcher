import { invoke } from "./invoke";

export type CurseforgeKeyStatus = "none" | "set" | "refused";

export type CurseforgeAccess = "key" | "app" | "none";

export const CURSEFORGE_UNAVAILABLE = "CurseForge is not available";
export const CURSEFORGE_NEEDS_KEY =
  "CurseForge needs an API key. Add yours in Settings.";

const keyListeners = new Set<() => void>();

function keyChanged(status: CurseforgeKeyStatus): CurseforgeKeyStatus {
  keyListeners.forEach((listener) => listener());
  return status;
}

export function getCurseforgeKeyStatus(): Promise<CurseforgeKeyStatus> {
  return invoke<CurseforgeKeyStatus>("curseforge_key_status");
}

export function setCurseforgeKey(key: string): Promise<CurseforgeKeyStatus> {
  return invoke<CurseforgeKeyStatus>("curseforge_key_set", { key }).then(
    keyChanged,
  );
}

export function clearCurseforgeKey(): Promise<CurseforgeKeyStatus> {
  return invoke<CurseforgeKeyStatus>("curseforge_key_clear").then(keyChanged);
}

export function getCurseforgeAccess(): Promise<CurseforgeAccess> {
  return invoke<CurseforgeAccess>("curseforge_access");
}

export function onCurseforgeKeyChange(listener: () => void): () => void {
  keyListeners.add(listener);
  return () => {
    keyListeners.delete(listener);
  };
}

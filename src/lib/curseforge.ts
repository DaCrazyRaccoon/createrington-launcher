import { invoke } from "./invoke";

export type CurseforgeKeyStatus = "none" | "set" | "refused";

export type CurseforgeKeyFailureKind =
  "malformed" | "refused" | "unreachable" | "client" | "store";

export interface CurseforgeKeyFailure {
  kind: CurseforgeKeyFailureKind;
  message: string;
}

export function getCurseforgeKeyStatus(): Promise<CurseforgeKeyStatus> {
  return invoke<CurseforgeKeyStatus>("curseforge_key_status");
}

export function setCurseforgeKey(key: string): Promise<CurseforgeKeyStatus> {
  return invoke<CurseforgeKeyStatus>("curseforge_key_set", { key });
}

export function clearCurseforgeKey(): Promise<CurseforgeKeyStatus> {
  return invoke<CurseforgeKeyStatus>("curseforge_key_clear");
}

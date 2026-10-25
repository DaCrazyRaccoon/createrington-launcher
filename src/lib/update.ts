import type { UpdateDownload } from "./generated/UpdateDownload";
import type { UpdateOffer } from "./generated/UpdateOffer";
import { invoke } from "./invoke";

export type { UpdateDownload, UpdateOffer };

export function checkForUpdate(): Promise<UpdateOffer | null> {
  return invoke<UpdateOffer | null>("update_check");
}

export function installUpdate(): Promise<void> {
  return invoke<void>("update_install");
}

export function getUpdateProgress(): Promise<UpdateDownload | null> {
  return invoke<UpdateDownload | null>("update_progress");
}

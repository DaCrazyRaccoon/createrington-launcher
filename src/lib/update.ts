import { invoke } from "./invoke";

export interface UpdateOffer {
  version: string;
  required: boolean;
  downloadUrl: string | null;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export function checkForUpdate(): Promise<UpdateOffer | null> {
  return invoke<UpdateOffer | null>("update_check");
}

export function installUpdate(): Promise<void> {
  return invoke<void>("update_install");
}

export function getUpdateProgress(): Promise<UpdateProgress | null> {
  return invoke<UpdateProgress | null>("update_progress");
}

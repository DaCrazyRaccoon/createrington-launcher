import { invoke } from "@tauri-apps/api/core";

export interface Origin {
  source: "createrington";
}

export interface Instance {
  id: string;
  name: string;
  origin: Origin;
  createdAt: number;
}

export function listInstances(): Promise<Instance[]> {
  return invoke<Instance[]>("instances_list");
}

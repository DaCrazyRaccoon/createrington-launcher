import icon from "../../src-tauri/icons/icon.png";
import wordmark from "../assets/createrington-wordmark.png";
import picture from "../assets/modpack-createrington.webp";
import type { Instance, Origin } from "./instances";

export interface Modpack {
  name: string;
  icon: string;
  picture: string;
  wordmark: string;
}

const ART: Record<Origin["source"], Omit<Modpack, "name">> = {
  createrington: { icon, picture, wordmark },
};

export function modpackOf(instance: Instance): Modpack {
  return { name: instance.name, ...ART[instance.origin.source] };
}

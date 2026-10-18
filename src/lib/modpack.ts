import icon from "../../src-tauri/icons/icon.png";
import wordmark from "../assets/createrington-wordmark.png";
import picture from "../assets/modpack-createrington.webp";
import type { Instance, Origin } from "./instances";

export interface Modpack {
  name: string;
  icon: string;
  fallbackIcon: string;
  picture: string;
  wordmark: string;
}

type Art = Pick<Modpack, "icon" | "picture" | "wordmark">;

const ART: Record<Origin["source"], Art> = {
  createrington: { icon, picture, wordmark },
  custom: { icon, picture, wordmark },
  modrinth: { icon, picture, wordmark },
};

export function modpackOf(instance: Instance): Modpack {
  const art = ART[instance.origin.source];
  const published = instance.project?.iconUrl;
  return {
    name: instance.name,
    ...art,
    icon: published ? published : art.icon,
    fallbackIcon: art.icon,
  };
}

export function modpackOfOffer(name: string, iconUrl: string | null): Modpack {
  const art = ART.createrington;
  return {
    name,
    ...art,
    icon: iconUrl ? iconUrl : art.icon,
    fallbackIcon: art.icon,
  };
}

export function withFallbackIcon(modpack: Modpack): Modpack {
  return { ...modpack, icon: modpack.fallbackIcon };
}

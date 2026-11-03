import icon from "../../src-tauri/icons/icon.png";
import wordmark from "../assets/createrington-wordmark.png";
import picture from "../assets/modpack-createrington.webp";
import lightPicture from "../assets/modpack-createrington-light.webp";
import type { Instance, Origin } from "./instances";

export interface Modpack {
  name: string;
  icon: string;
  fallbackIcon: string;
  picture: string;
  lightPicture: string;
  wordmark: string;
  branded: boolean;
}

type Art = Pick<Modpack, "icon" | "picture" | "lightPicture" | "wordmark">;

const ART: Record<Origin["source"], Art> = {
  createrington: { icon, picture, lightPicture, wordmark },
  custom: { icon, picture, lightPicture, wordmark },
  modrinth: { icon, picture, lightPicture, wordmark },
  curseforge: { icon, picture, lightPicture, wordmark },
};

export function pictureOf(modpack: Modpack, dark: boolean): string {
  return dark ? modpack.picture : modpack.lightPicture;
}

export function modpackOf(instance: Instance): Modpack {
  const art = ART[instance.origin.source];
  const published = instance.project?.iconUrl;
  return {
    name: instance.name,
    ...art,
    icon: published ? published : art.icon,
    fallbackIcon: art.icon,
    branded: instance.origin.source === "createrington",
  };
}

export function withFallbackIcon(modpack: Modpack): Modpack {
  return { ...modpack, icon: modpack.fallbackIcon };
}

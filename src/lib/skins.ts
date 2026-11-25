import { open, save } from "@tauri-apps/plugin-dialog";
import { plural } from "./format";
import type { Profile } from "./generated/Profile";
import type { DefaultSkin } from "./generated/DefaultSkin";
import type { OfferedSkins } from "./generated/OfferedSkins";
import type { SavedSkin } from "./generated/SavedSkin";
import type { SkinSource } from "./generated/SkinSource";
import type { SkinVariant } from "./generated/SkinVariant";
import type { TrendingSkin } from "./generated/TrendingSkin";
import { invoke } from "./invoke";

export type {
  DefaultSkin,
  OfferedSkins,
  SavedSkin,
  SkinSource,
  SkinVariant,
  TrendingSkin,
};

export interface Skin {
  key: string;
  name: string | null;
  caption: string | null;
  note: string | null;
  picture: string;
  variant: SkinVariant;
  texture: string | null;
  source: SkinSource | null;
  saved: string | null;
}

const SKIN_EXTENSION = "png";
const NO_SKINS: OfferedSkins = { defaults: [], trending: [] };

export const NEW_SKIN_NAME = "New skin";
export const GAME_RUNNING_HINT = "Close the game to change your skin";
export const OFFLINE_HINT = "Minecraft cannot be reached right now";

export function listSavedSkins(): Promise<SavedSkin[]> {
  return invoke<SavedSkin[]>("skins_saved");
}

export function getOfferedSkins(): Promise<OfferedSkins> {
  return invoke<OfferedSkins>("skins_offered").catch(() => NO_SKINS);
}

export function addSkin(path: string): Promise<SavedSkin> {
  return invoke<SavedSkin>("skin_add", { path });
}

export function removeSkin(id: string): Promise<void> {
  return invoke<void>("skin_remove", { id });
}

export function wearSkin(
  source: SkinSource,
  variant: SkinVariant,
): Promise<Profile> {
  return invoke<Profile>("skin_wear", { source, variant });
}

export function keepPaintedSkin(
  name: string,
  variant: SkinVariant,
  image: string,
  replaces: string | null,
): Promise<SavedSkin> {
  return invoke<SavedSkin>("skin_keep", { name, variant, image, replaces });
}

export function exportSkin(path: string, image: string): Promise<void> {
  return invoke<void>("skin_export", { path, image });
}

export function chooseSkinTarget(name: string): Promise<string | null> {
  return save({
    defaultPath: `${fileNameOf(name)}.${SKIN_EXTENSION}`,
    filters: [{ name: "Skin", extensions: [SKIN_EXTENSION] }],
  });
}

export function fileNameOf(name: string): string {
  const safe = name.replace(/[<>:"/\\|?*]/g, "").trim();
  return safe === "" ? "skin" : safe;
}

export function imageOf(dataUrl: string): string {
  return dataUrl.slice(dataUrl.indexOf(",") + 1);
}

export function paintedNameOf(skin: Skin | null): string {
  if (!skin) return NEW_SKIN_NAME;
  if (skin.saved) return skin.name ?? NEW_SKIN_NAME;
  return skin.name ? `${skin.name}, edited` : NEW_SKIN_NAME;
}

export function chooseSkinFile(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: "Skin", extensions: [SKIN_EXTENSION] }],
  });
}

export function isSkinFile(path: string): boolean {
  return path.toLowerCase().endsWith(`.${SKIN_EXTENSION}`);
}

export function textureOf(url: string | null): string | null {
  if (!url) return null;
  const last = url.slice(url.lastIndexOf("/") + 1);
  return /^[0-9a-f]{1,64}$/.test(last) ? last : null;
}

export function wearersLabel(players: number): string {
  return `${players.toLocaleString("en-US")} ${plural(players, "player")}`;
}

export function skinOfSaved(saved: SavedSkin): Skin {
  return {
    key: `saved:${saved.id}`,
    name: saved.name,
    caption: null,
    note: null,
    picture: saved.picture,
    variant: saved.variant,
    texture: saved.texture,
    source: { from: "saved", id: saved.id },
    saved: saved.id,
  };
}

export function skinOfDefault(skin: DefaultSkin): Skin {
  return {
    key: `texture:${skin.texture}`,
    name: skin.name,
    caption: null,
    note: "Default skin",
    picture: skin.url,
    variant: skin.variant,
    texture: skin.texture,
    source: { from: "texture", texture: skin.texture },
    saved: null,
  };
}

export function skinOfTrending(skin: TrendingSkin): Skin {
  return {
    key: `texture:${skin.texture}`,
    name: null,
    caption: wearersLabel(skin.players),
    note: `Worn by ${wearersLabel(skin.players)}`,
    picture: skin.url,
    variant: skin.variant,
    texture: skin.texture,
    source: { from: "texture", texture: skin.texture },
    saved: null,
  };
}

export function skinOfProfile(profile: Profile): Skin | null {
  if (!profile.skinUrl) return null;
  const texture = textureOf(profile.skinUrl);
  return {
    key: "worn",
    name: profile.name,
    caption: null,
    note: null,
    picture: profile.skinUrl,
    variant: profile.skinVariant,
    texture,
    source: texture ? { from: "texture", texture } : null,
    saved: null,
  };
}

export function isWorn(skin: Skin, profile: Profile): boolean {
  const worn = textureOf(profile.skinUrl);
  return skin.key === "worn" || (worn !== null && skin.texture === worn);
}

export function ownSkinsOf(saved: SavedSkin[], profile: Profile): Skin[] {
  const kept = saved.map(skinOfSaved);
  const worn = skinOfProfile(profile);
  if (!worn) return kept;
  const wornKept = kept.find((skin) => isWorn(skin, profile));
  if (wornKept) {
    return [wornKept, ...kept.filter((skin) => skin !== wornKept)];
  }
  return [worn, ...kept];
}

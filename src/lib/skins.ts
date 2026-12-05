import { i18n } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Profile } from "./generated/Profile";
import type { DefaultSkin } from "./generated/DefaultSkin";
import type { OfferedSkins } from "./generated/OfferedSkins";
import type { PlayerSkin } from "./generated/PlayerSkin";
import type { SavedSkin } from "./generated/SavedSkin";
import type { SkinSource } from "./generated/SkinSource";
import type { SkinVariant } from "./generated/SkinVariant";
import type { TrendingSkin } from "./generated/TrendingSkin";
import { invoke } from "./invoke";

export type {
  DefaultSkin,
  OfferedSkins,
  PlayerSkin,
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

export const NEW_SKIN_NAME = msg`New skin`;
export const PAINTED_SKIN_NAME = msg`My skin`;
export const LONGEST_SKIN_NAME = 40;
export const LONGEST_PLAYER_NAME = 16;
export const GAME_RUNNING_HINT = msg`Close the game to change your skin`;
export const OFFLINE_HINT = msg`Could not reach Minecraft`;

export function listSavedSkins(): Promise<SavedSkin[]> {
  return invoke<SavedSkin[]>("skins_saved");
}

export function getOfferedSkins(): Promise<OfferedSkins> {
  return invoke<OfferedSkins>("skins_offered").catch(() => NO_SKINS);
}

export function getPlayerSkin(name: string): Promise<PlayerSkin> {
  return invoke<PlayerSkin>("skin_of_player", { name });
}

export function addSkin(path: string): Promise<SavedSkin> {
  return invoke<SavedSkin>("skin_add", { path });
}

export function renameSkin(id: string, name: string): Promise<SavedSkin> {
  return invoke<SavedSkin>("skin_rename", { id, name });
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
    filters: [{ name: t`Skin`, extensions: [SKIN_EXTENSION] }],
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
  if (!skin) return i18n._(PAINTED_SKIN_NAME);
  const { name } = skin;
  if (skin.saved) return name ?? i18n._(PAINTED_SKIN_NAME);
  return name ? t`${name} (edited)` : i18n._(PAINTED_SKIN_NAME);
}

export function chooseSkinFile(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: t`Skin`, extensions: [SKIN_EXTENSION] }],
  });
}

export function isSkinFile(path: string): boolean {
  return path.toLowerCase().endsWith(`.${SKIN_EXTENSION}`);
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
    note: t`Default skin`,
    picture: skin.url,
    variant: skin.variant,
    texture: skin.texture,
    source: { from: "texture", texture: skin.texture },
    saved: null,
  };
}

export function skinOfTrending(skin: TrendingSkin): Skin {
  const players = skin.players;
  return {
    key: `texture:${skin.texture}`,
    name: null,
    caption: plural(players, { one: "# player", other: "# players" }),
    note: plural(players, {
      one: "Worn by # player",
      other: "Worn by # players",
    }),
    picture: skin.url,
    variant: skin.variant,
    texture: skin.texture,
    source: { from: "texture", texture: skin.texture },
    saved: null,
  };
}

export function skinOfProfile(profile: Profile): Skin | null {
  if (!profile.skinUrl) return null;
  const texture = profile.skinTexture;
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
  const worn = profile.skinTexture;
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

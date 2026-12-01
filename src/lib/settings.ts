import { t } from "@lingui/core/macro";
import type { Choice } from "./generated/Choice";
import type { ContentSite } from "./generated/ContentSite";
import type { InstanceOptions } from "./generated/InstanceOptions";
import type { LauncherChange } from "./generated/LauncherChange";
import type { LauncherUpdates } from "./generated/LauncherUpdates";
import type { LauncherValues } from "./generated/LauncherValues";
import type { OptionsChange } from "./generated/OptionsChange";
import type { Overrides } from "./generated/Overrides";
import type { Own } from "./generated/Own";
import type { Page } from "./generated/Page";
import type { ReduceMotion } from "./generated/ReduceMotion";
import type { ReleaseLevel } from "./generated/ReleaseLevel";
import type { StartPage } from "./generated/StartPage";
import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export type {
  Choice,
  ContentSite,
  InstanceOptions,
  LauncherChange,
  LauncherUpdates,
  LauncherValues,
  OptionsChange,
  Overrides,
  Own,
  ReduceMotion,
  ReleaseLevel,
  StartPage,
};

type SiteKey = "curseforgeShown" | "modrinthShown";

type ContentKey = SiteKey | "createringtonPacksShown" | "defaultSite";

export interface ContentPreferences {
  sites: ContentSite[];
  createrington: boolean;
  defaultSite: ContentSite;
}

const SITES: [ContentSite, SiteKey][] = [
  ["curseforge", "curseforgeShown"],
  ["modrinth", "modrinthShown"],
];

const ALL_SITES: ContentSite[] = SITES.map(([site]) => site);

export const DEFAULT_CONTENT: ContentPreferences = {
  sites: ALL_SITES,
  createrington: true,
  defaultSite: "curseforge",
};

export function contentPreferences(
  values: Pick<LauncherValues, ContentKey> | null,
): ContentPreferences {
  if (!values) return DEFAULT_CONTENT;
  const sites = SITES.filter(([, key]) => values[key]).map(([site]) => site);
  return {
    sites: sites.length > 0 ? sites : ALL_SITES,
    createrington: values.createringtonPacksShown,
    defaultSite: values.defaultSite,
  };
}

export function offeredSites(
  content: ContentPreferences,
  blocked: ContentSite | null,
): ContentSite[] {
  if (content.sites.some((site) => site !== blocked)) return content.sites;
  return ALL_SITES.filter((site) => site !== blocked);
}

export function firstSite(
  content: ContentPreferences,
  blocked: ContentSite | null,
): ContentSite {
  const offered = offeredSites(content, blocked);
  const open = offered.filter((site) => site !== blocked);
  if (open.includes(content.defaultSite)) return content.defaultSite;
  return open[0] ?? offered[0];
}

type ShownKey =
  "serversShown" | "savesShown" | "screenshotsShown" | "schematicsShown";

type HideablePage = Extract<
  Page,
  "servers" | "saves" | "screenshots" | "schematics"
>;

const HIDEABLE: [HideablePage, ShownKey][] = [
  ["servers", "serversShown"],
  ["saves", "savesShown"],
  ["screenshots", "screenshotsShown"],
  ["schematics", "schematicsShown"],
];

export function hiddenPages(
  values: Pick<LauncherValues, ShownKey> | null,
): HideablePage[] {
  if (!values) return [];
  return HIDEABLE.filter(([, key]) => !values[key]).map(([page]) => page);
}

export function typedText(text: string): string {
  return text === ""
    ? t({
        message: "None",
        context: "Instance setting value",
        comment: "An instance sets no value of its own here",
      })
    : text;
}

export function switchText(on: boolean): string {
  return on
    ? t({ message: "On", comment: "State of a switch an instance sets" })
    : t({ message: "Off", comment: "State of a switch an instance sets" });
}

export function ownersOf<T>(
  entries: Own<T>[] | undefined,
  text: (value: T) => string,
): Own<string>[] | null {
  if (!entries) return null;
  return entries.map(({ instance, value }) => ({
    instance,
    value: text(value),
  }));
}

export function choiceOf<T>(own: T | null): Choice<T> {
  return own === null ? { kind: "launcher" } : { kind: "custom", value: own };
}

export function getOverrides(): Promise<Overrides> {
  return invoke<Overrides>("launcher_overrides_get");
}

export function getLauncherSettings(): Promise<LauncherValues> {
  return invoke<LauncherValues>("launcher_settings_get");
}

export function takeSetAsideSettings(): Promise<string | null> {
  return invoke<string | null>("settings_set_aside_take");
}

export function setAsideText(kept: string): string {
  return t`Could not read the launcher settings, so the defaults apply. The old file is kept as ${kept}.`;
}

export function saveLauncherSettings(
  change: LauncherChange,
): Promise<LauncherValues> {
  return invoke<LauncherValues>("launcher_settings_save", { change });
}

export function resetLauncherSettings(): Promise<LauncherValues> {
  return invoke<LauncherValues>("launcher_settings_reset");
}

export function getOptions(instance: string): Promise<InstanceOptions> {
  return invokeFor<InstanceOptions>("options_get", instance);
}

export function saveOptions(
  instance: string,
  change: OptionsChange,
): Promise<InstanceOptions> {
  return invokeFor<InstanceOptions>("options_save", instance, { change });
}

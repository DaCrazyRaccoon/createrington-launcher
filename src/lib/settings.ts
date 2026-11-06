import type { InstanceOptions } from "./generated/InstanceOptions";
import type { LauncherChange } from "./generated/LauncherChange";
import type { LauncherValues } from "./generated/LauncherValues";
import type { OptionsChange } from "./generated/OptionsChange";
import type { Overrides } from "./generated/Overrides";
import type { OwnText } from "./generated/OwnText";
import type { Page } from "./generated/Page";
import type { ReduceMotion } from "./generated/ReduceMotion";
import type { StartPage } from "./generated/StartPage";
import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export type {
  InstanceOptions,
  LauncherChange,
  LauncherValues,
  OptionsChange,
  Overrides,
  ReduceMotion,
  StartPage,
};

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

const NONE = "None";

export function textOwners(
  entries: OwnText[],
): { instance: OwnText["instance"]; value: string }[] {
  return entries.map(({ instance, text }) => ({
    instance,
    value: text === "" ? NONE : text,
  }));
}

export function getOverrides(): Promise<Overrides> {
  return invoke<Overrides>("launcher_overrides_get");
}

export function getLauncherSettings(): Promise<LauncherValues> {
  return invoke<LauncherValues>("launcher_settings_get");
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

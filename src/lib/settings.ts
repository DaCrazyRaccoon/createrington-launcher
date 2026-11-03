import type { InstanceOptions } from "./generated/InstanceOptions";
import type { LauncherChange } from "./generated/LauncherChange";
import type { LauncherValues } from "./generated/LauncherValues";
import type { OptionsChange } from "./generated/OptionsChange";
import type { Overrides } from "./generated/Overrides";
import type { OwnMemory } from "./generated/OwnMemory";
import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export type {
  InstanceOptions,
  LauncherChange,
  LauncherValues,
  OptionsChange,
  Overrides,
  OwnMemory,
};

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

export function getOptions(instance: string): Promise<InstanceOptions> {
  return invokeFor<InstanceOptions>("options_get", instance);
}

export function saveOptions(
  instance: string,
  change: OptionsChange,
): Promise<InstanceOptions> {
  return invokeFor<InstanceOptions>("options_save", instance, { change });
}

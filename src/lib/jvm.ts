import { open } from "@tauri-apps/plugin-dialog";
import type { FlagPreset } from "./generated/FlagPreset";
import type { GarbageCollector } from "./generated/GarbageCollector";
import type { JavaInfo } from "./generated/JavaInfo";
import type { JavaSetting } from "./generated/JavaSetting";
import type { JvmSettings } from "./generated/JvmSettings";
import type { OtherJava } from "./generated/OtherJava";
import type { PresetInfo } from "./generated/PresetInfo";
import { invokeFor } from "./instances";

export type {
  FlagPreset,
  GarbageCollector,
  JavaInfo,
  JavaSetting,
  JvmSettings,
  OtherJava,
  PresetInfo,
};

export const COLLECTOR_NAMES: Record<GarbageCollector, string> = {
  default: "Java's default (G1)",
  zgc: "ZGC, generational",
  shenandoah: "Shenandoah",
};

export function getJvm(instance: string): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_get", instance);
}

export function setJvmJava(
  instance: string,
  path: string | null,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_java", instance, { path });
}

export function setJvmCollector(
  instance: string,
  collector: GarbageCollector,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_collector", instance, { collector });
}

export function setJvmPreset(
  instance: string,
  preset: FlagPreset | null,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_preset", instance, { preset });
}

export function setJvmFlags(
  instance: string,
  flags: string,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_flags", instance, { flags });
}

export function resetJvm(instance: string): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_reset", instance);
}

export function chooseJavaFile(): Promise<string | null> {
  return open({ multiple: false, directory: false, title: "Choose a Java" });
}

export function javaName(java: JavaInfo): string {
  return java.vendor
    ? `Java ${java.version} by ${java.vendor}`
    : `Java ${java.version}`;
}

export function isJvmDefault(settings: JvmSettings): boolean {
  return (
    settings.java.kind === "launcher" &&
    settings.collector === "default" &&
    settings.preset === null &&
    settings.extraFlags === ""
  );
}

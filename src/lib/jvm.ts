import { open } from "@tauri-apps/plugin-dialog";
import type { GarbageCollector } from "./generated/GarbageCollector";
import type { JavaInfo } from "./generated/JavaInfo";
import type { JavaSetting } from "./generated/JavaSetting";
import type { JvmSettings } from "./generated/JvmSettings";
import type { OtherJava } from "./generated/OtherJava";
import { invokeFor } from "./instances";

export type { GarbageCollector, JavaInfo, JavaSetting, JvmSettings, OtherJava };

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

export function setJvmFlags(
  instance: string,
  flags: string,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_flags", instance, { flags });
}

export function setJvmFlagsOn(
  instance: string,
  on: boolean,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_flags_on", instance, { on });
}

export function setJvmEnvironment(
  instance: string,
  environment: string,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_environment", instance, {
    environment,
  });
}

export function setJvmEnvironmentOn(
  instance: string,
  on: boolean,
): Promise<JvmSettings> {
  return invokeFor<JvmSettings>("jvm_set_environment_on", instance, { on });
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
    settings.extraFlags === "" &&
    settings.extraFlagsOn &&
    settings.environment === "" &&
    settings.environmentOn
  );
}

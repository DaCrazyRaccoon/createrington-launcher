import { open } from "@tauri-apps/plugin-dialog";
import type { JavaInfo } from "./generated/JavaInfo";
import type { JavaSetting } from "./generated/JavaSetting";
import type { JvmSettings } from "./generated/JvmSettings";
import type { OptionsChange } from "./generated/OptionsChange";
import type { OtherJava } from "./generated/OtherJava";

export type { JavaInfo, JavaSetting, JvmSettings, OtherJava };

export function chooseJavaFile(): Promise<string | null> {
  return open({ multiple: false, directory: false, title: "Choose a Java" });
}

export function javaName(java: JavaInfo): string {
  return java.vendor
    ? `Java ${java.version} by ${java.vendor}`
    : `Java ${java.version}`;
}

export function flagsInEffect(jvm: JvmSettings): string {
  return jvm.extraFlagsOn ? jvm.extraFlags : jvm.launcherFlags;
}

export function flagsOffChange(jvm: JvmSettings): OptionsChange {
  return jvm.launcherFlags === ""
    ? { extraFlagsOn: false }
    : { extraFlags: "", extraFlagsOn: true };
}

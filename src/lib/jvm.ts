import { msg, t } from "@lingui/core/macro";
import { open } from "@tauri-apps/plugin-dialog";
import type { JavaInfo } from "./generated/JavaInfo";
import type { JavaSetting } from "./generated/JavaSetting";
import type { JvmSettings } from "./generated/JvmSettings";
import type { LauncherJvm } from "./generated/LauncherJvm";
import type { LauncherValues } from "./generated/LauncherValues";
import type { OptionsChange } from "./generated/OptionsChange";
import type { OtherJava } from "./generated/OtherJava";
import type { PickedJava } from "./generated/PickedJava";
import { backupsKey } from "./backups";
import { launcherWindowKey } from "./game-window";
import { hooksKey } from "./hooks";

export type { JavaInfo, JavaSetting, JvmSettings, OtherJava, PickedJava };

export const LAUNCHER_JAVA = msg`Launcher's Java`;
export const FLAGS_EXAMPLE =
  "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false";
export const ENVIRONMENT_EXAMPLE = "MESA_GL_VERSION_OVERRIDE=4.5";

export function chooseJavaFile(): Promise<string | null> {
  return open({ multiple: false, directory: false, title: t`Select Java` });
}

export function javaName(java: JavaInfo): string {
  const { version, vendor } = java;
  return vendor ? t`Java ${version} by ${vendor}` : `Java ${version}`;
}

export function flagsInEffect(jvm: JvmSettings): string {
  return jvm.extraFlagsOn ? jvm.extraFlags : jvm.launcherFlags;
}

export function flagsOffChange(jvm: JvmSettings): OptionsChange {
  return jvm.launcherFlags === ""
    ? { extraFlagsOn: false }
    : { extraFlags: "", extraFlagsOn: true };
}

export function launcherKeyOf(launcher: LauncherValues): string {
  const jvm: LauncherJvm = launcher.jvm;
  return [
    launcher.memory.launcherMb,
    jvm.java.kind === "own" ? jvm.java.path : "",
    jvm.extraFlagsOn ? jvm.extraFlags : "",
    jvm.environmentOn ? jvm.environment : "",
    hooksKey(launcher.hooks),
    launcherWindowKey(launcher),
    backupsKey(launcher),
  ].join("\n");
}

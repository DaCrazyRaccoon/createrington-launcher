import { open } from "@tauri-apps/plugin-dialog";
import type { JavaInfo } from "./generated/JavaInfo";
import type { JvmSettings } from "./generated/JvmSettings";

export type { JavaInfo, JvmSettings };

export function chooseJavaFile(): Promise<string | null> {
  return open({ multiple: false, directory: false, title: "Choose a Java" });
}

export function javaName(java: JavaInfo): string {
  return java.vendor
    ? `Java ${java.version} by ${java.vendor}`
    : `Java ${java.version}`;
}

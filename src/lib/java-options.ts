import { t } from "@lingui/core/macro";
import { javaName, type JavaSetting, type OtherJava } from "./jvm";

export interface JavaOption {
  path: string;
  label: string;
  problem: string | null;
}

export function knownJavas(
  java: JavaSetting,
  others: OtherJava[],
): JavaOption[] {
  const known: JavaOption[] = [];
  if (java.kind === "own") {
    known.push({
      path: java.path,
      label: java.java ? javaName(java.java) : java.path,
      problem: java.problem,
    });
  }
  for (const other of others) {
    if (known.some((option) => option.path === other.path)) continue;
    const name = other.java ? javaName(other.java) : other.path;
    const instance = other.instance;
    known.push({
      path: other.path,
      label: t`${name} · ${instance}`,
      problem: null,
    });
  }
  return known;
}

export function optionsWith(
  known: JavaOption[],
  chosen: string | null,
): JavaOption[] {
  if (chosen === null || known.some((option) => option.path === chosen)) {
    return known;
  }
  return [...known, { path: chosen, label: chosen, problem: null }];
}

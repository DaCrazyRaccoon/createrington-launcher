import { describe, expect, test } from "vitest";
import { knownJavas, optionsWith, type JavaOption } from "./java-options";
import type { JavaInfo, JavaSetting, OtherJava } from "./jvm";

const TEMURIN: JavaInfo = {
  path: "C:/java/bin/javaw.exe",
  version: "21.0.4",
  major: 21,
  vendor: "Eclipse Adoptium",
};
const PLAIN: JavaInfo = {
  path: "D:/jdk17/javaw.exe",
  version: "17.0.9",
  major: 17,
  vendor: null,
};

const LAUNCHER: JavaSetting = {
  kind: "launcher",
  java: TEMURIN,
  problem: null,
};

function own(java: JavaInfo | null, problem: string | null): JavaSetting {
  return { kind: "own", path: "C:/java/bin/javaw.exe", java, problem };
}

function other(
  path: string,
  instance: string,
  java: JavaInfo | null,
): OtherJava {
  return { path, instance, java };
}

describe("knownJavas", () => {
  test("lists nothing while the launcher's Java is used and no instance has its own", () => {
    expect(knownJavas(LAUNCHER, [])).toEqual([]);
  });

  test("names the instance's own Java first, with what is wrong with it", () => {
    expect(knownJavas(own(TEMURIN, "It is too old"), [])).toEqual([
      {
        path: "C:/java/bin/javaw.exe",
        label: "Java 21.0.4 by Eclipse Adoptium",
        problem: "It is too old",
      },
    ]);
  });

  test("shows the path of a Java that could not be read", () => {
    expect(knownJavas(own(null, "Not a Java"), [])[0].label).toBe(
      "C:/java/bin/javaw.exe",
    );
  });

  test("offers the Javas of other instances with the instance that uses each", () => {
    const known = knownJavas(LAUNCHER, [
      other("D:/jdk17/javaw.exe", "Vanilla", PLAIN),
      other("D:/broken/javaw.exe", "Old", null),
    ]);

    expect(known).toEqual([
      {
        path: "D:/jdk17/javaw.exe",
        label: "Java 17.0.9 · Vanilla",
        problem: null,
      },
      {
        path: "D:/broken/javaw.exe",
        label: "D:/broken/javaw.exe · Old",
        problem: null,
      },
    ]);
  });

  test("lists a path once, as the instance's own before another instance's", () => {
    const known = knownJavas(own(TEMURIN, null), [
      other("C:/java/bin/javaw.exe", "Vanilla", TEMURIN),
      other("D:/jdk17/javaw.exe", "Vanilla", PLAIN),
      other("D:/jdk17/javaw.exe", "Old", PLAIN),
    ]);

    expect(known.map((option) => option.label)).toEqual([
      "Java 21.0.4 by Eclipse Adoptium",
      "Java 17.0.9 · Vanilla",
    ]);
  });
});

describe("optionsWith", () => {
  const known: JavaOption[] = [
    { path: "D:/jdk17/javaw.exe", label: "Java 17.0.9", problem: null },
  ];

  test("adds a chosen path that is not known yet, labelled by its path", () => {
    expect(optionsWith(known, "E:/new/javaw.exe")).toEqual([
      ...known,
      { path: "E:/new/javaw.exe", label: "E:/new/javaw.exe", problem: null },
    ]);
  });

  test("leaves the list alone for a known path and for no choice", () => {
    expect(optionsWith(known, "D:/jdk17/javaw.exe")).toBe(known);
    expect(optionsWith(known, null)).toBe(known);
  });
});

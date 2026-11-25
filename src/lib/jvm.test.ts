import { describe, expect, it } from "vitest";
import type { LauncherValues } from "./generated/LauncherValues";
import {
  flagsInEffect,
  flagsOffChange,
  javaName,
  launcherKeyOf,
  type JvmSettings,
} from "./jvm";

function jvm(part: Partial<JvmSettings>): JvmSettings {
  return {
    java: { kind: "launcher", java: null, problem: null },
    otherJavas: [],
    launcherFlags: "",
    launcherEnvironment: "",
    extraFlags: "",
    extraFlagsOn: false,
    environment: "",
    environmentOn: false,
    ...part,
  };
}

describe("flagsInEffect", () => {
  it("is the instance's own flags when they are on, else the launcher's", () => {
    expect(flagsInEffect(jvm({ launcherFlags: "-XX:+UseZGC" }))).toBe(
      "-XX:+UseZGC",
    );
    expect(
      flagsInEffect(
        jvm({
          launcherFlags: "-XX:+UseZGC",
          extraFlags: "-Dfoo=bar",
          extraFlagsOn: true,
        }),
      ),
    ).toBe("-Dfoo=bar");
    expect(
      flagsInEffect(jvm({ launcherFlags: "-XX:+UseZGC", extraFlagsOn: true })),
    ).toBe("");
    expect(flagsInEffect(jvm({ extraFlags: "-Dfoo=bar" }))).toBe("");
  });
});

describe("flagsOffChange", () => {
  it("turns the instance's own flags off when the launcher passes none", () => {
    expect(
      flagsOffChange(jvm({ extraFlags: "-Dfoo=bar", extraFlagsOn: true })),
    ).toEqual({ extraFlagsOn: false });
  });

  it("pins the instance to no arguments of its own when the launcher passes some", () => {
    const launcher = { launcherFlags: "-XX:+UseZGC" };
    expect(
      flagsOffChange(
        jvm({ ...launcher, extraFlags: "-Dfoo=bar", extraFlagsOn: true }),
      ),
    ).toEqual({ extraFlags: "", extraFlagsOn: true });
    expect(flagsOffChange(jvm(launcher))).toEqual({
      extraFlags: "",
      extraFlagsOn: true,
    });
  });
});

describe("javaName", () => {
  it("names a Java by its version and, when known, who built it", () => {
    const java = { path: "C:/java/javaw.exe", version: "21.0.4", major: 21 };
    expect(javaName({ ...java, vendor: "Eclipse Adoptium" })).toBe(
      "Java 21.0.4 by Eclipse Adoptium",
    );
    expect(javaName({ ...java, vendor: null })).toBe("Java 21.0.4");
    expect(javaName({ ...java, vendor: "" })).toBe("Java 21.0.4");
  });
});

describe("launcherKeyOf", () => {
  const STORED = {
    memory: { launcherMb: 6144 },
    jvm: {
      java: { kind: "launcher", java: null, problem: null },
      extraFlags: "",
      extraFlagsOn: false,
      environment: "",
      environmentOn: false,
    },
    hooks: {
      preLaunch: "",
      preLaunchOn: false,
      wrapper: "",
      wrapperOn: false,
      postExit: "",
      postExitOn: false,
    },
    windowSize: null,
    windowSizeOn: false,
    fullscreen: false,
    backupsOnExit: true,
    backupsKept: { count: 5, min: 1, max: 20 },
    theme: "dark",
  } as unknown as LauncherValues;

  function withJvm(part: Partial<LauncherValues["jvm"]>): LauncherValues {
    return { ...STORED, jvm: { ...STORED.jvm, ...part } };
  }

  const REACHES_THE_GAME: [string, LauncherValues][] = [
    [
      "the memory",
      { ...STORED, memory: { ...STORED.memory, launcherMb: 8192 } },
    ],
    [
      "a Java of the player's own",
      withJvm({
        java: {
          kind: "own",
          path: "D:/jdk/javaw.exe",
          java: null,
          problem: null,
        },
      }),
    ],
    [
      "Java arguments that are on",
      withJvm({ extraFlags: "-Xss4m", extraFlagsOn: true }),
    ],
    [
      "variables that are on",
      withJvm({ environment: "A=1", environmentOn: true }),
    ],
    [
      "a command that is on",
      {
        ...STORED,
        hooks: { ...STORED.hooks, wrapper: "gamemoderun", wrapperOn: true },
      },
    ],
    ["fullscreen", { ...STORED, fullscreen: true }],
    [
      "a window size that is on",
      {
        ...STORED,
        windowSize: { width: 1280, height: 720 },
        windowSizeOn: true,
      },
    ],
    ["backups switched off", { ...STORED, backupsOnExit: false }],
    [
      "the number of backups kept",
      { ...STORED, backupsKept: { ...STORED.backupsKept, count: 3 } },
    ],
  ];

  it.each(REACHES_THE_GAME)("changes with %s", (_, changed) => {
    expect(launcherKeyOf(changed)).not.toBe(launcherKeyOf(STORED));
  });

  it("stays the same for what is typed but switched off and for what the game never sees", () => {
    const key = launcherKeyOf(STORED);
    expect(launcherKeyOf(withJvm({ extraFlags: "-Xss4m" }))).toBe(key);
    expect(launcherKeyOf(withJvm({ environment: "A=1" }))).toBe(key);
    expect(
      launcherKeyOf({
        ...STORED,
        hooks: { ...STORED.hooks, wrapper: "gamemoderun" },
      }),
    ).toBe(key);
    expect(launcherKeyOf({ ...STORED, theme: "light" })).toBe(key);
    expect(launcherKeyOf({ ...STORED })).toBe(key);
  });
});

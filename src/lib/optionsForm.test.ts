import { describe, expect, test } from "vitest";
import { SIZE_NOT_WHOLE } from "./gameWindow";
import {
  JVM_RESET,
  optionsChangeOf,
  optionsRefusalOf,
  optionsValuesOf,
  rowChoiceOf,
  type OptionsValues,
} from "./optionsForm";
import type { InstanceOptions } from "./settings";

const LAUNCHERS: InstanceOptions = {
  contentManagement: false,
  memory: {
    launcherMb: 6144,
    customMb: null,
    minMb: 2048,
    maxMb: 16384,
    stepMb: 512,
  },
  jvm: {
    java: { kind: "launcher", java: null, problem: null },
    otherJavas: [],
    launcherFlags: "-XX:+UseZGC",
    launcherEnvironment: "",
    extraFlags: "",
    extraFlagsOn: false,
    environment: "",
    environmentOn: false,
  },
  hooks: {
    launcherPreLaunch: "",
    launcherWrapper: "",
    launcherPostExit: "",
    preLaunch: "",
    preLaunchOn: false,
    wrapper: "",
    wrapperOn: false,
    postExit: "",
    postExitOn: false,
  },
  window: {
    launcherSize: { width: 1280, height: 720 },
    launcherFullscreen: true,
    size: null,
    fullscreen: null,
  },
  backups: {
    launcherOn: true,
    launcherKept: { count: 5, min: 1, max: 20 },
    on: null,
    kept: null,
  },
};

const OWN: InstanceOptions = {
  contentManagement: true,
  memory: { ...LAUNCHERS.memory, customMb: 8192 },
  jvm: {
    ...LAUNCHERS.jvm,
    java: {
      kind: "own",
      path: "D:/jdk/bin/javaw.exe",
      java: null,
      problem: null,
    },
    extraFlags: "-Xss2m",
    extraFlagsOn: true,
    environment: "A=1",
    environmentOn: true,
  },
  hooks: {
    ...LAUNCHERS.hooks,
    preLaunch: "sync.exe pull",
    preLaunchOn: true,
    wrapper: "gamemoderun",
    wrapperOn: true,
    postExit: "sync.exe push",
    postExitOn: true,
  },
  window: {
    ...LAUNCHERS.window,
    size: { width: 1920, height: 1080 },
    fullscreen: false,
  },
  backups: { ...LAUNCHERS.backups, on: false, kept: 3 },
};

const VALUES = optionsValuesOf(LAUNCHERS, 6144);
const OWN_VALUES = optionsValuesOf(OWN, 6144);

function sent(changes: Partial<OptionsValues>, from = VALUES) {
  const change = optionsChangeOf(changes, { ...from, ...changes });
  return Object.fromEntries(
    Object.entries(change).filter(([, value]) => value !== undefined),
  );
}

describe("optionsValuesOf", () => {
  test("an instance with nothing of its own shows the launcher's values behind each switch", () => {
    expect(VALUES).toEqual({
      contentManagement: false,
      memoryOwn: false,
      customMb: 6144,
      javaOwn: false,
      java: null,
      extraFlags: "",
      extraFlagsOn: false,
      environment: "",
      environmentOn: false,
      preLaunch: "",
      preLaunchOn: false,
      wrapper: "",
      wrapperOn: false,
      postExit: "",
      postExitOn: false,
      windowOwn: false,
      windowWidth: "",
      windowHeight: "",
      fullscreenOwn: false,
      fullscreen: true,
      backupsOwn: false,
      backupsOnExit: true,
      keptOwn: false,
      backupsKept: 5,
    });
  });

  test("the memory slider starts from the launcher's setting as it is now, not as the options read it", () => {
    expect(optionsValuesOf(LAUNCHERS, 4096).customMb).toBe(4096);
  });

  test("an instance with everything of its own shows its own values", () => {
    expect(OWN_VALUES).toEqual({
      contentManagement: true,
      memoryOwn: true,
      customMb: 8192,
      javaOwn: true,
      java: "D:/jdk/bin/javaw.exe",
      extraFlags: "-Xss2m",
      extraFlagsOn: true,
      environment: "A=1",
      environmentOn: true,
      preLaunch: "sync.exe pull",
      preLaunchOn: true,
      wrapper: "gamemoderun",
      wrapperOn: true,
      postExit: "sync.exe push",
      postExitOn: true,
      windowOwn: true,
      windowWidth: "1920",
      windowHeight: "1080",
      fullscreenOwn: true,
      fullscreen: false,
      backupsOwn: true,
      backupsOnExit: false,
      keptOwn: true,
      backupsKept: 3,
    });
  });
});

describe("optionsChangeOf", () => {
  test("sends nothing that was not changed", () => {
    expect(sent({})).toEqual({});
    expect(sent({ contentManagement: true })).toEqual({
      contentManagement: true,
    });
  });

  test("a typed line and its switch travel as they are, each only when changed", () => {
    expect(sent({ extraFlagsOn: true })).toEqual({ extraFlagsOn: true });
    expect(sent({ extraFlags: "-Xss2m" })).toEqual({ extraFlags: "-Xss2m" });
    expect(
      sent({
        environment: "A=1",
        environmentOn: true,
        preLaunch: "a",
        preLaunchOn: true,
        wrapper: "b",
        wrapperOn: true,
        postExit: "c",
        postExitOn: true,
      }),
    ).toEqual({
      environment: "A=1",
      environmentOn: true,
      preLaunch: "a",
      preLaunchOn: true,
      wrapper: "b",
      wrapperOn: true,
      postExit: "c",
      postExitOn: true,
    });
  });

  test("a value of its own travels as a custom choice, with the value shown when only the switch moved", () => {
    expect(sent({ memoryOwn: true })).toEqual({
      memory: { kind: "custom", value: 6144 },
    });
    expect(sent({ memoryOwn: true, customMb: 8192 })).toEqual({
      memory: { kind: "custom", value: 8192 },
    });
    expect(sent({ fullscreenOwn: true })).toEqual({
      fullscreen: { kind: "custom", value: true },
    });
    expect(sent({ backupsOwn: true, backupsOnExit: false })).toEqual({
      backupsOnExit: { kind: "custom", value: false },
    });
    expect(sent({ keptOwn: true, backupsKept: 9 })).toEqual({
      backupsKept: { kind: "custom", value: 9 },
    });
    expect(sent({ javaOwn: true, java: "D:/jdk/bin/javaw.exe" })).toEqual({
      java: { kind: "custom", value: "D:/jdk/bin/javaw.exe" },
    });
    expect(
      sent({ windowOwn: true, windowWidth: "1600", windowHeight: "900" }),
    ).toEqual({
      windowSize: { kind: "custom", value: { width: 1600, height: 900 } },
    });
  });

  test("a value changed while its switch stays on travels with the other half as stored", () => {
    expect(sent({ customMb: 4096 }, OWN_VALUES)).toEqual({
      memory: { kind: "custom", value: 4096 },
    });
    expect(sent({ windowHeight: "1200" }, OWN_VALUES)).toEqual({
      windowSize: { kind: "custom", value: { width: 1920, height: 1200 } },
    });
    expect(sent({ fullscreen: true }, OWN_VALUES)).toEqual({
      fullscreen: { kind: "custom", value: true },
    });
  });

  test("going back to the launcher's value travels as the launcher choice", () => {
    expect(
      sent(
        {
          memoryOwn: false,
          javaOwn: false,
          windowOwn: false,
          fullscreenOwn: false,
          backupsOwn: false,
          keptOwn: false,
        },
        OWN_VALUES,
      ),
    ).toEqual({
      memory: { kind: "launcher" },
      java: { kind: "launcher" },
      windowSize: { kind: "launcher" },
      fullscreen: { kind: "launcher" },
      backupsOnExit: { kind: "launcher" },
      backupsKept: { kind: "launcher" },
    });
  });
});

describe("optionsRefusalOf", () => {
  test("lets values through that can be saved", () => {
    expect(optionsRefusalOf(VALUES)).toBeNull();
    expect(optionsRefusalOf(OWN_VALUES)).toBeNull();
  });

  test("asks for a Java before Custom is saved without one", () => {
    expect(optionsRefusalOf({ ...VALUES, javaOwn: true })).toEqual({
      field: "java",
      message: "Choose a Java, or switch back to Launcher",
    });
  });

  test("refuses a size of its own that is not two whole numbers, and ignores what is typed while the launcher's applies", () => {
    const typed = { windowWidth: "wide", windowHeight: "480" };

    expect(optionsRefusalOf({ ...VALUES, windowOwn: true, ...typed })).toEqual({
      field: "windowWidth",
      message: SIZE_NOT_WHOLE,
    });
    expect(optionsRefusalOf({ ...VALUES, ...typed })).toBeNull();
  });
});

describe("rowChoiceOf", () => {
  test.each([
    ["memory", "memoryOwn"],
    ["java", "javaOwn"],
    ["extraFlags", "extraFlagsOn"],
    ["environment", "environmentOn"],
    ["preLaunch", "preLaunchOn"],
    ["wrapper", "wrapperOn"],
    ["postExit", "postExitOn"],
    ["window", "windowOwn"],
    ["fullscreen", "fullscreenOwn"],
    ["backups", "backupsOwn"],
    ["kept", "keptOwn"],
  ] as const)(
    "Custom on the %s row turns %s on and keeps what was typed",
    (row, field) => {
      expect(rowChoiceOf(row, true)).toEqual({ [field]: true });
    },
  );

  test("Launcher turns the switch off and forgets the row's unsaved values", () => {
    const window = rowChoiceOf("window", false);

    expect(window).toEqual({ windowOwn: false });
    expect(Object.keys(window)).toEqual([
      "windowOwn",
      "windowWidth",
      "windowHeight",
    ]);
    expect(Object.keys(rowChoiceOf("postExit", false))).toEqual([
      "postExitOn",
      "postExit",
    ]);
  });
});

describe("JVM_RESET", () => {
  test("goes back to the launcher's Java and clears both typed lines", () => {
    expect(JVM_RESET).toEqual({
      javaOwn: false,
      extraFlags: "",
      extraFlagsOn: false,
      environment: "",
      environmentOn: false,
    });
    expect("java" in JVM_RESET).toBe(true);
  });
});

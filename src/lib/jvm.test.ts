import { describe, expect, it } from "vitest";
import { flagsInEffect, flagsOffChange, type JvmSettings } from "./jvm";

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
    neededMajor: null,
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

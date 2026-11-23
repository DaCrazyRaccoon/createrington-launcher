import type { InstanceOptions } from "@/lib/settings";

export const OPTIONS: InstanceOptions = {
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
    launcherFlags: "",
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
    launcherSize: null,
    launcherFullscreen: false,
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

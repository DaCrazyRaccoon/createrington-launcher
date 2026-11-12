import { describe, expect, test } from "vitest";
import type { InstallStatus, PackState } from "./install";
import type { Origin } from "./instances";
import {
  canAskSite,
  buttonLabel,
  refusalOf,
  labelOnly,
  locksContent,
  percent,
  progressFigures,
  runsAtOnce,
  settled,
  shownStatusOf,
  statusProgress,
  summary,
  type Activity,
  type Purpose,
} from "./mainAction";

const IDLE: Activity = { status: "idle" };

function pack(state: Partial<PackState>): PackState {
  return {
    action: "play",
    installed: "1.0.0",
    latest: "1.0.0",
    kept: false,
    behind: false,
    game: null,
    ...state,
  };
}

describe("summary", () => {
  test("our pack behind the newest release is an update", () => {
    const state = pack({ action: "update", latest: "1.1.0", behind: true });
    expect(summary(IDLE, state)).toBe("Update ready");
    expect(buttonLabel(IDLE, state)).toBe("Update");
  });

  test("our pack kept on an older release says so", () => {
    const state = pack({ latest: "1.1.0", kept: true, behind: true });
    expect(summary(IDLE, state)).toBe(`Kept on 1.0.0`);
    expect(buttonLabel(IDLE, state)).toBe("Play");
  });

  test("another pack behind its site's newest version says so and stays playable", () => {
    const state = pack({ latest: "1.1.0", behind: true });
    expect(summary(IDLE, state)).toBe("Update available");
    expect(buttonLabel(IDLE, state)).toBe("Play");
  });

  test("a pack on the newest version is up to date", () => {
    expect(summary(IDLE, pack({}))).toBe("Up to date");
    expect(summary(IDLE, pack({ latest: null }))).toBe("Installed");
  });
});

describe("settled", () => {
  test("an install read without the app keeps the newest release the window knew", () => {
    const local = pack({ installed: "1.1.0", latest: null });
    const before = pack({ action: "update", latest: "1.1.0", behind: true });
    expect(settled(local, before)).toEqual(
      pack({ installed: "1.1.0", latest: "1.1.0" }),
    );
    expect(summary(IDLE, settled(local, before))).toBe("Up to date");
  });

  test("an older release picked to keep stays kept", () => {
    const local = pack({ latest: null, kept: true });
    const before = pack({ latest: "1.1.0", behind: true });
    expect(summary(IDLE, settled(local, before))).toBe("Kept on 1.0.0");
  });

  test("a release the window did not know as the newest is only installed until the app is asked", () => {
    const local = pack({ installed: "1.2.0", latest: null });
    const before = pack({ latest: "1.1.0", behind: true });
    expect(settled(local, before)).toBe(local);
    expect(summary(IDLE, settled(local, before))).toBe("Installed");
  });

  test("a state that names its newest release, or nothing known before, is taken as it is", () => {
    const file = pack({ latest: "2.0.0" });
    expect(settled(file, pack({ latest: "1.1.0" }))).toBe(file);
    const local = pack({ latest: null });
    expect(settled(local, null)).toBe(local);
  });
});

describe("refusalOf", () => {
  test("our pack asks a player who is not a member to apply instead of installing", () => {
    expect(refusalOf(true, "not-a-member", "install")).toBe("apply");
    expect(refusalOf(true, "not-a-member", "update")).toBe("apply");
    expect(refusalOf(true, "banned", "install")).toBe("banned");
  });

  test("what is installed stays playable, and other packs are not refused", () => {
    expect(refusalOf(true, "not-a-member", "play")).toBeNull();
    expect(refusalOf(true, "banned", "play")).toBeNull();
    expect(refusalOf(false, "not-a-member", "install")).toBeNull();
    expect(refusalOf(true, "member", "install")).toBeNull();
    expect(refusalOf(true, "unknown", "install")).toBeNull();
  });

  test("the door names the button while nothing runs", () => {
    const state = pack({ action: "install", installed: null });
    expect(buttonLabel(IDLE, state, "apply")).toBe("Apply to join");
    expect(buttonLabel(IDLE, state, "banned")).toBe("Not available");
    expect(buttonLabel(IDLE, state)).toBe("Install");
    const playing: Activity = {
      status: "playing",
      joined: true,
      backingUp: false,
    };
    expect(buttonLabel(playing, state, "apply")).toBe("Stop");
    expect(summary(playing, state)).toBe("Running");
    const backingUp: Activity = { ...playing, backingUp: true };
    expect(buttonLabel(backingUp, state)).toBe("Backing up");
    expect(summary(backingUp, state)).toBe("Backing up");
  });
});

describe("canAskSite", () => {
  const ours: Origin = { source: "createrington", slug: "createrington" };
  const modrinth: Origin = {
    source: "modrinth",
    projectId: null,
    versionId: null,
  };
  const curseforge: Origin = {
    source: "curseforge",
    projectId: null,
    fileId: null,
  };
  const member = { membership: "member" as const, appReachable: true };
  const memberOffline = { membership: "member" as const, appReachable: false };
  const outsider = { membership: "not-a-member" as const, appReachable: true };

  test("our pack asks the app only for a member it can reach", () => {
    expect(canAskSite(ours, member, "app")).toBe(true);
    expect(canAskSite(ours, memberOffline, "app")).toBe(false);
    expect(canAskSite(ours, outsider, "none")).toBe(false);
  });

  test("a Modrinth pack asks its site whoever the player is", () => {
    expect(canAskSite(modrinth, outsider, "none")).toBe(true);
    expect(canAskSite(modrinth, memberOffline, "app")).toBe(true);
  });

  test("a CurseForge pack asks with the key, or through an app that answers", () => {
    expect(canAskSite(curseforge, outsider, "key")).toBe(true);
    expect(canAskSite(curseforge, member, "app")).toBe(true);
    expect(canAskSite(curseforge, memberOffline, "app")).toBe(false);
    expect(canAskSite(curseforge, outsider, "none")).toBe(false);
    expect(canAskSite(curseforge, member, null)).toBe(false);
  });
});

describe("runsAtOnce", () => {
  test("opening runs nothing", () => {
    expect(runsAtOnce("open", "install")).toBe(false);
    expect(runsAtOnce("open", "play")).toBe(false);
  });

  test("running takes the main action whatever it is", () => {
    expect(runsAtOnce("run", "install")).toBe(true);
    expect(runsAtOnce("run", "update")).toBe(true);
    expect(runsAtOnce("run", "play")).toBe(true);
  });

  test("a new instance installs but never starts the game", () => {
    expect(runsAtOnce("install", "install")).toBe(true);
    expect(runsAtOnce("install", "update")).toBe(false);
    expect(runsAtOnce("install", "play")).toBe(false);
  });
});

function installing(purpose: Purpose | null): Activity {
  return {
    status: "installing",
    purpose,
    current: null,
    joined: purpose === null || purpose === "content",
    watchedMs: 0,
  };
}

describe("locksContent", () => {
  test("an idle modpack takes content changes", () => {
    expect(locksContent({ status: "idle" })).toBe(false);
  });

  test("a content download leaves the page open, changes wait their turn", () => {
    expect(locksContent(installing("content"))).toBe(false);
  });

  const PACK_RUNS: (Purpose | null)[] = [
    "install",
    "update",
    "play",
    "repair",
    "remove",
    null,
  ];

  test.each(PACK_RUNS)("a run of the pack itself (%s) locks", (purpose) => {
    expect(locksContent(installing(purpose))).toBe(true);
  });

  test("a running game locks", () => {
    expect(
      locksContent({ status: "playing", joined: false, backingUp: false }),
    ).toBe(true);
    expect(
      locksContent({ status: "playing", joined: true, backingUp: true }),
    ).toBe(true);
  });
});

describe("statusProgress", () => {
  function status(waiting: InstallStatus["waiting"]): InstallStatus {
    return {
      running: true,
      step: "java",
      waiting,
      cancellable: true,
      progress: { done: 5, total: 10, filesDone: 1, filesTotal: 3 },
    };
  }

  test("a run that waits says whose install it waits for", () => {
    expect(statusProgress(status("modpack"))).toEqual({
      label: "Waiting for another instance to finish",
      done: 0,
      total: 0,
      filesDone: 0,
      filesTotal: 0,
    });
    expect(statusProgress(status("launcher")).label).toBe(
      "Waiting for another launcher to finish",
    );
  });

  test("a run that waits for nobody shows its step", () => {
    expect(statusProgress(status(null))).toEqual({
      label: "Downloading...",
      done: 5,
      total: 10,
      filesDone: 1,
      filesTotal: 3,
    });
  });

  test("a run that prepares shows its figures without filling the bar", () => {
    const preparing = statusProgress({ ...status(null), step: "prepare" });
    expect(preparing.label).toBe("Preparing...");
    expect(progressFigures(preparing)).toBe("1 of 3 files · 0 of 0 MB");
    expect(percent(preparing)).toBe(0);
    expect(percent(statusProgress(status(null)))).toBe(50);
  });
});

describe("shownStatusOf", () => {
  const running: InstallStatus = {
    running: true,
    step: "pack",
    waiting: null,
    cancellable: true,
    progress: { done: 99, total: 100, filesDone: 4, filesTotal: 5 },
  };
  const ended: InstallStatus = {
    running: false,
    step: null,
    waiting: null,
    cancellable: false,
    progress: { done: 100, total: 100, filesDone: 0, filesTotal: 0 },
  };

  test("a run that is on is shown as it is told", () => {
    expect(shownStatusOf(null, running)).toBe(running);
    expect(shownStatusOf(ended, running)).toBe(running);
    const next = { ...running, step: null };
    expect(shownStatusOf(running, next)).toBe(next);
  });

  test("a run that ended keeps what it showed last and can no longer be cancelled", () => {
    const shown = shownStatusOf(running, ended);
    expect(shown).toEqual({ ...running, running: false, cancellable: false });
    expect(percent(statusProgress(shown))).toBe(99);
    expect(statusProgress(shown).label).toBe("Downloading...");
  });

  test("the end told a second time changes nothing", () => {
    const shown = shownStatusOf(running, ended);
    expect(shownStatusOf(shown, ended)).toEqual(shown);
  });

  test("nothing shown before leaves the status as it is told", () => {
    expect(shownStatusOf(null, ended)).toBe(ended);
  });
});

describe("progressFigures", () => {
  const BYTES_PER_MB = 1_000_000;

  test("shows the files of the step next to the size of the run", () => {
    expect(
      progressFigures({
        label: "Downloading...",
        done: 120 * BYTES_PER_MB,
        total: 512 * BYTES_PER_MB,
        filesDone: 4,
        filesTotal: 270,
      }),
    ).toBe("4 of 270 files · 120 of 512 MB");
  });

  test("leaves out what is not counted", () => {
    expect(
      progressFigures({
        label: "Downloading...",
        done: 0,
        total: 512 * BYTES_PER_MB,
        filesDone: 0,
        filesTotal: 0,
      }),
    ).toBe("0 of 512 MB");
    expect(progressFigures(labelOnly("Preparing..."))).toBeNull();
  });
});

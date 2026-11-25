import { describe, expect, test } from "vitest";
import type { InstallStatus, PackState } from "./install";
import type { Origin } from "./instances";
import {
  IDLE,
  actionOf,
  afterFailure,
  canAskSite,
  canCancel,
  buttonLabel,
  finishedOf,
  installProgress,
  installing,
  isWorking,
  refusalOf,
  labelOnly,
  locksContent,
  percent,
  playing,
  progressFigures,
  replacedNames,
  retryOf,
  runsAtOnce,
  settled,
  shownStatusOf,
  statusProgress,
  summary,
  type Activity,
  type Outcome,
  type Purpose,
} from "./mainAction";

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

describe("locksContent", () => {
  test("an idle modpack takes content changes", () => {
    expect(locksContent({ status: "idle" })).toBe(false);
  });

  test("a content download leaves the page open, changes wait their turn", () => {
    expect(locksContent(installing("content", true))).toBe(false);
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
    expect(locksContent(installing(purpose, purpose === null))).toBe(true);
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

describe("installing and playing", () => {
  test("a run this window started has a purpose, one it joined may not", () => {
    expect(installing("repair", false)).toEqual({
      status: "installing",
      purpose: "repair",
      current: null,
      joined: false,
      watchedMs: 0,
    });
    const current: InstallStatus = {
      running: true,
      step: "pack",
      waiting: null,
      cancellable: true,
      progress: { done: 0, total: 0, filesDone: 0, filesTotal: 0 },
    };
    expect(installing(null, true, current)).toMatchObject({
      purpose: null,
      current,
      joined: true,
    });
  });

  test("a joined run is named after its step: a copy, a removal, else an install", () => {
    const status = (step: InstallStatus["step"]): InstallStatus => ({
      running: true,
      step,
      waiting: null,
      cancellable: true,
      progress: { done: 0, total: 0, filesDone: 0, filesTotal: 0 },
    });
    const at = (step: InstallStatus["step"]) =>
      installing(null, true, status(step));
    expect(buttonLabel(at("import"), null)).toBe("Copying");
    expect(summary(at("import"), null)).toBe("Copying");
    expect(buttonLabel(at("remove"), null)).toBe("Removing");
    expect(buttonLabel(at("pack"), null)).toBe("Installing");
    expect(buttonLabel(at(null), null)).toBe("Installing");
    const started = installing("install", false, status("import"));
    expect(buttonLabel(started, null)).toBe("Installing");
  });

  test("a game starts without a backup running", () => {
    expect(playing(false)).toEqual({
      status: "playing",
      joined: false,
      backingUp: false,
    });
    expect(playing(true)).toMatchObject({ joined: true });
  });
});

describe("finishedOf", () => {
  const outcome = { replaced: [{ name: "Sodium", path: "mods/sodium.jar" }] };

  test("names the release the instance settled on and what the pack replaced", () => {
    expect(finishedOf("update", outcome, pack({ installed: "1.1.0" }))).toEqual(
      { purpose: "update", version: "1.1.0", replaced: ["Sodium"] },
    );
  });

  test("says nothing when the instance could not be read afterwards", () => {
    expect(finishedOf("repair", outcome, null)).toBeNull();
  });

  test("a run that left nothing to read, a removal, is told without a version", () => {
    expect(finishedOf("remove", null, null)).toEqual({
      purpose: "remove",
      version: null,
      replaced: [],
    });
  });
});

describe("afterFailure", () => {
  const NOW = 1_700_000_000_000;
  const offline = { kind: "network", message: "Offline." };

  test("a failure of something started ends it and offers that again", () => {
    expect(afterFailure(offline, "release", NOW)).toEqual({
      activity: IDLE,
      refused: null,
      outcome: {
        kind: "failed",
        message: "Offline.",
        retry: "release",
        manual: [],
        retryAt: null,
      },
    });
  });

  test("a failed check leaves what runs alone", () => {
    const after = afterFailure(offline, "check", NOW);
    expect(after.activity).toBeNull();
    expect(after.outcome).toMatchObject({
      message: "Offline.",
      retry: "check",
    });
  });

  test("an error that is no failure gets the sentence of what was tried", () => {
    const sentences = (
      ["action", "release", "repair", "remove", "check"] as const
    ).map((retry) => afterFailure(new Error("x"), retry, NOW).outcome);
    expect(sentences).toMatchObject([
      { message: "The game could not be started.", retry: "action" },
      { message: "The release could not be installed.", retry: "release" },
      { message: "The game files could not be checked.", retry: "repair" },
      { message: "The instance could not be removed.", retry: "check" },
      { message: "The instance could not be checked.", retry: "check" },
    ]);
  });

  test("a removal is tried again only when it stopped half way", () => {
    const half = { kind: "remove", message: "A file is in use." };
    expect(afterFailure(half, "remove", NOW).outcome).toMatchObject({
      retry: "remove",
    });
    expect(afterFailure(offline, "remove", NOW).outcome).toMatchObject({
      retry: "check",
    });
  });

  test("an instance that is gone and a cancelled run end without a word", () => {
    const quiet = { activity: IDLE, outcome: null, refused: null };
    const gone = { kind: "unknown-instance", message: "x" };
    const cancelled = { kind: "cancelled", message: "x" };
    expect(afterFailure(gone, "action", NOW)).toEqual(quiet);
    expect(afterFailure(cancelled, "release", NOW)).toEqual(quiet);
    expect(afterFailure(gone, "check", NOW)).toEqual({
      ...quiet,
      activity: null,
    });
  });

  test("a run or a game that is already going is joined", () => {
    const running = { kind: "in-progress", message: "x" };
    const played = { kind: "already-running", message: "x" };
    expect(afterFailure(running, "repair", NOW)).toEqual({
      activity: installing(null, true),
      outcome: null,
      refused: null,
    });
    expect(afterFailure(played, "action", NOW)).toEqual({
      activity: playing(true),
      outcome: null,
      refused: null,
    });
    expect(afterFailure(running, "check", NOW)).toMatchObject({
      activity: null,
      outcome: { kind: "failed", retry: "check" },
    });
  });

  test("a session that ran out is handed to the sign-in, with no failure shown", () => {
    const expired = { kind: "signed-out", message: "Sign in again." };
    expect(afterFailure(expired, "action", NOW)).toEqual({
      activity: IDLE,
      outcome: null,
      refused: { kind: "session-expired", message: "Sign in again." },
    });
  });

  test("a failed hook is shown as the hook, a hook failure without one as a failure", () => {
    const failure = { hook: "pre-launch", problem: "Exit 1", output: "" };
    const hooked = { kind: "hook", message: "x", hook: failure };
    expect(afterFailure(hooked, "action", NOW).outcome).toEqual({
      kind: "hook",
      failure,
    });
    const bare = { kind: "hook", message: "The hook failed." };
    expect(afterFailure(bare, "action", NOW).outcome).toMatchObject({
      kind: "failed",
      message: "The hook failed.",
    });
  });

  test("carries the files to fetch by hand and the moment to try again", () => {
    const manual = [{ name: "a.jar" }];
    const byHand = { kind: "manual-files", message: "x", manual };
    expect(afterFailure(byHand, "action", NOW).outcome).toMatchObject({
      manual,
    });
    const limited = { kind: "rate-limited", message: "x", retryAfter: 7 };
    expect(afterFailure(limited, "release", NOW).outcome).toMatchObject({
      retryAt: NOW + 7000,
    });
  });
});

describe("retryOf", () => {
  test("a failure names what to try again, a failed hook the main action", () => {
    const failed: Outcome = {
      kind: "failed",
      message: "x",
      retry: "repair",
      manual: [],
      retryAt: null,
    };
    const failure = { hook: "pre-launch", problem: "x", output: "" } as const;
    expect(retryOf(failed)).toBe("repair");
    expect(retryOf({ kind: "hook", failure })).toBe("action");
  });

  test("a crash and no outcome leave nothing to try again", () => {
    expect(retryOf({ kind: "crashed", code: 1, cause: null })).toBeNull();
    expect(retryOf(null)).toBeNull();
  });
});

describe("actionOf", () => {
  test("is what the pack's state asks for, and Play while the state is not read", () => {
    expect(actionOf(pack({ action: "update" }))).toBe("update");
    expect(actionOf(pack({ action: "install" }))).toBe("install");
    expect(actionOf(null)).toBe("play");
  });
});

describe("replacedNames", () => {
  test("names what the pack replaced, in the order it was replaced", () => {
    expect(
      replacedNames({
        replaced: [
          { name: "Sodium", path: "mods/sodium.jar" },
          { name: "Iris", path: "mods/iris.jar" },
        ],
      }),
    ).toEqual(["Sodium", "Iris"]);
    expect(replacedNames({ replaced: [] })).toEqual([]);
  });
});

describe("a run and its first second", () => {
  function status(part: Partial<InstallStatus>): InstallStatus {
    return {
      running: true,
      step: "pack",
      waiting: null,
      cancellable: true,
      progress: { done: 5, total: 10, filesDone: 1, filesTotal: 3 },
      ...part,
    };
  }

  function run(
    purpose: Purpose | null,
    current: InstallStatus | null,
    watchedMs = 0,
  ): Activity {
    return {
      status: "installing",
      purpose,
      current,
      joined: false,
      watchedMs,
    };
  }

  const CHECKING = status({ step: null });

  test("installProgress shows the step of a run and nothing without one", () => {
    expect(installProgress(run("install", status({})))).toEqual({
      label: "Downloading...",
      done: 5,
      total: 10,
      filesDone: 1,
      filesTotal: 3,
    });
    expect(installProgress(run("install", null))).toEqual(
      labelOnly("Preparing..."),
    );
    expect(installProgress(IDLE)).toBeNull();
    expect(installProgress(playing(false))).toBeNull();
  });

  test("canCancel follows what the run says can be stopped", () => {
    expect(canCancel(run("install", status({})))).toBe(true);
    expect(canCancel(run("install", status({ cancellable: false })))).toBe(
      false,
    );
    expect(canCancel(run("install", null))).toBe(false);
    expect(canCancel(IDLE)).toBe(false);
    expect(canCancel(playing(false))).toBe(false);
  });

  test("the check before Play offers no Cancel and does not count as work in its first second", () => {
    expect(canCancel(run("play", CHECKING, 999))).toBe(false);
    expect(isWorking(run("play", CHECKING, 999))).toBe(false);
    expect(isWorking(run("play", null))).toBe(false);

    expect(canCancel(run("play", CHECKING, 1000))).toBe(true);
    expect(isWorking(run("play", CHECKING, 1000))).toBe(true);
  });

  test("a Play that has a step or waits for another install is work at once", () => {
    const stepping = run("play", status({ step: "minecraft" }));
    const waiting = run("play", status({ step: null, waiting: "modpack" }));

    expect(isWorking(stepping)).toBe(true);
    expect(canCancel(stepping)).toBe(true);
    expect(isWorking(waiting)).toBe(true);
    expect(canCancel(waiting)).toBe(true);
  });

  test("isWorking is true for any other run from the start and false at rest", () => {
    expect(isWorking(run("install", null))).toBe(true);
    expect(isWorking(run("content", CHECKING))).toBe(true);
    expect(isWorking(run(null, null))).toBe(true);
    expect(isWorking(IDLE)).toBe(false);
    expect(isWorking(playing(false))).toBe(false);
  });
});

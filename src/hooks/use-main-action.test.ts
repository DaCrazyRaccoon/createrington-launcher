import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Membership } from "@/lib/auth";
import type { GameExit, GameFailure } from "@/lib/game";
import type { HookFailure } from "@/lib/hooks";
import type { InstallStatus, PackState, ReleaseGame } from "@/lib/install";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { showFailure } from "@/components/toasts/show";
import { renderHookWith } from "@/test/render";
import { useMainAction } from "./use-main-action";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const IDLE_STATUS: InstallStatus = {
  running: false,
  step: null,
  waiting: null,
  cancellable: false,
  progress: { done: 0, total: 0, filesDone: 0, filesTotal: 0 },
};

const PROGRESS = { done: 40, total: 100, filesDone: 2, filesTotal: 5 };

const DOWNLOADING: InstallStatus = {
  running: true,
  step: "pack",
  waiting: null,
  cancellable: true,
  progress: PROGRESS,
};

const ENDED: InstallStatus = {
  ...IDLE_STATUS,
  progress: { ...PROGRESS, done: 100, filesDone: 0, filesTotal: 0 },
};

const GAME: ReleaseGame = {
  minecraftVersion: "1.21.1",
  loader: "neoforge",
  loaderVersion: "21.1.249",
};

const UP_TO_DATE: PackState = {
  action: "play",
  installed: "1.3.4",
  latest: "1.3.4",
  kept: false,
  behind: false,
  game: GAME,
};

const NOT_INSTALLED: PackState = {
  ...UP_TO_DATE,
  action: "install",
  installed: null,
};

const OUTDATED: PackState = { ...UP_TO_DATE, action: "update" };

const CLEAN_EXIT: GameExit = {
  end: { kind: "closed" },
  postExit: null,
  backups: null,
};

interface Setup {
  instance?: () => string;
  ours?: boolean;
  membership?: Membership;
  commands?: Commands;
}

function start({
  instance = () => "pack",
  ours = true,
  membership = "member",
  commands = {},
}: Setup) {
  const onFinished = vi.fn();
  const onGone = vi.fn(() => Promise.resolve());
  const onRefused = vi.fn();
  const rendered = renderHookWith(
    () =>
      useMainAction({
        instance: instance(),
        ours,
        membership,
        askApp: true,
        onRefused,
        onGone,
        onFinished,
        onBackedUp: () => undefined,
        onDescribed: () => undefined,
      }),
    {
      install_status: IDLE_STATUS,
      game_status: false,
      ...commands,
    },
  );
  return { ...rendered, onFinished, onGone, onRefused };
}

const OTHER_OUTDATED: PackState = { ...OUTDATED, installed: "1.3.3" };

const KEPT_OLDER: PackState = {
  ...UP_TO_DATE,
  installed: "1.3.3",
  kept: true,
  behind: true,
};

const NOTHING_REPLACED = { replaced: [] };
const REPLACED = { replaced: [{ name: "Sodium", path: "mods/sodium.jar" }] };
const OFFLINE = { kind: "network", message: "Offline." };

function stateOf(states: Record<string, PackState>) {
  return ({ instance }: Args) => states[String(instance)];
}

function calm() {
  return act(() => new Promise<void>((done) => setTimeout(done, 20)));
}

describe("useMainAction for our pack", () => {
  test("offers Play when the newest release is installed", async () => {
    const { result } = start({ commands: { pack_state: UP_TO_DATE } });

    await waitFor(() => expect(result.current.checked).toBe(true));

    expect(result.current.label).toBe("Play");
    expect(result.current.summary).toBe("Up to date");
  });

  test("offers Update when a newer release is out", async () => {
    const { result } = start({ commands: { pack_state: OUTDATED } });

    await waitFor(() => expect(result.current.checked).toBe(true));

    expect(result.current.label).toBe("Update");
    expect(result.current.summary).toBe("Update ready");
  });

  test("installs, reports the release and then offers Play", async () => {
    const install = deferred<{ replaced: [] }>();
    const { result, backend, onFinished } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_start: () => install.promise,
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));

    act(() => result.current.run());

    expect(result.current.label).toBe("Installing");
    expect(result.current.busy).toBe(true);
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );
    backend.answer("pack_state", UP_TO_DATE);
    await act(async () => install.resolve({ replaced: [] }));

    await waitFor(() => expect(result.current.label).toBe("Play"));
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "install",
      version: "1.3.4",
      replaced: [],
    });
  });

  test("counts an install as done and says so when the instance it replaces could not be removed", async () => {
    const stays =
      "The import is done, but the instance it replaces is still in your library: The game is running.";
    const install = deferred<{ replaced: []; instanceStays: string }>();
    const { result, backend, onFinished } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_start: () => install.promise,
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));

    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );
    backend.answer("pack_state", UP_TO_DATE);
    await act(async () =>
      install.resolve({ replaced: [], instanceStays: stays }),
    );

    await waitFor(() => expect(result.current.label).toBe("Play"));
    expect(showFailure).toHaveBeenCalledWith(stays);
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "install",
      version: "1.3.4",
      replaced: [],
    });
    expect(result.current.outcome).toBeNull();
  });

  test("keeps the progress where it was, without Cancel, from the end of the run until Play", async () => {
    const install = deferred<{ replaced: [] }>();
    const { result, backend } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_start: () => install.promise,
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_status").length).toBeGreaterThan(1),
    );
    await act(() =>
      emit("install-status", { instance: "pack", status: DOWNLOADING }),
    );
    expect(result.current.progress).toMatchObject({
      label: "Downloading...",
      done: 40,
    });
    expect(result.current.cancellable).toBe(true);

    const settling = deferred<PackState>();
    backend.answer("pack_state", () => settling.promise);
    await act(() =>
      emit("install-status", { instance: "pack", status: ENDED }),
    );
    await act(async () => install.resolve({ replaced: [] }));

    expect(result.current.label).toBe("Installing");
    expect(result.current.working).toBe(true);
    expect(result.current.progress).toMatchObject({
      label: "Downloading...",
      done: 40,
    });
    expect(result.current.cancellable).toBe(false);

    backend.answer("pack_state", UP_TO_DATE);
    await act(async () => settling.resolve(UP_TO_DATE));
    await waitFor(() => expect(result.current.label).toBe("Play"));
  });

  test("turns into Stop while the game runs and back to Play when it closes", async () => {
    const game = deferred<GameExit>();
    const { result, backend } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: { replaced: [] },
        game_start: () => game.promise,
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.run());

    await waitFor(() => expect(result.current.label).toBe("Stop"));
    expect(result.current.playing).toBe(true);
    expect(backend.argsOf("install_start")[0]).toMatchObject({
      instance: "pack",
      notify: false,
    });
    await act(async () => game.resolve(CLEAN_EXIT));
    expect(result.current.label).toBe("Play");
    expect(result.current.playing).toBe(false);
  });

  test("reports a crash with its code and cause, and nothing after a game the player stopped", async () => {
    const exits: GameExit[] = [
      {
        ...CLEAN_EXIT,
        end: { kind: "crashed", code: 1, cause: { kind: "out-of-memory" } },
      },
      { ...CLEAN_EXIT, end: { kind: "stopped" } },
    ];
    const { result } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: { replaced: [] },
        game_start: () => exits.shift(),
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.run());

    await waitFor(() => expect(result.current.outcome).not.toBeNull());
    expect(result.current.outcome).toEqual({
      kind: "crashed",
      code: 1,
      cause: { kind: "out-of-memory" },
    });
    expect(result.current.label).toBe("Play");

    act(() => result.current.run());

    await waitFor(() => expect(exits).toHaveLength(0));
    await calm();
    expect(result.current.outcome).toBeNull();
    expect(result.current.label).toBe("Play");
  });

  test("shows the failure and offers to retry it", async () => {
    const { result } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_start: fails({ kind: "network", message: "Offline." }),
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));

    act(() => result.current.run());

    await waitFor(() => expect(result.current.outcome).not.toBeNull());
    expect(result.current.outcome).toMatchObject({
      kind: "failed",
      message: "Offline.",
      retry: "action",
    });
    expect(result.current.label).toBe("Install");
  });

  test("asks a player who is not a member to apply instead of installing", async () => {
    const { result, backend } = start({
      membership: "not-a-member",
      commands: { pack_state: NOT_INSTALLED, apply_open: null },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    expect(result.current.label).toBe("Apply to join");
    act(() => result.current.run());

    await waitFor(() => expect(backend.argsOf("apply_open")).toHaveLength(1));
    expect(backend.argsOf("install_start")).toHaveLength(0);
  });

  test("tells the player when the apply page could not be opened", async () => {
    const closed = { kind: "browser", message: "Could not open your browser." };
    const { result } = start({
      membership: "not-a-member",
      commands: { pack_state: NOT_INSTALLED, apply_open: fails(closed) },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.run());

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(closed));
  });
});

describe("useMainAction joining what already runs", () => {
  test("follows an install by its events and ends with it", async () => {
    const { result, backend } = start({
      commands: { pack_state: NOT_INSTALLED, install_status: DOWNLOADING },
    });
    await waitFor(() => expect(result.current.label).toBe("Installing"));
    await waitFor(() => expect(result.current.progress?.done).toBe(40));

    await act(() =>
      emit("install-status", {
        instance: "pack",
        status: { ...DOWNLOADING, progress: { ...PROGRESS, done: 90 } },
      }),
    );
    expect(result.current.progress?.done).toBe(90);
    await act(() =>
      emit("install-status", { instance: "other", status: IDLE_STATUS }),
    );
    expect(result.current.label).toBe("Installing");

    const settling = deferred<PackState>();
    backend.answer("install_status", ENDED);
    backend.answer("pack_state", () => settling.promise);
    await act(() =>
      emit("install-status", { instance: "pack", status: ENDED }),
    );
    expect(result.current.label).toBe("Installing");
    expect(result.current.progress?.done).toBe(90);
    expect(result.current.cancellable).toBe(false);

    backend.answer("pack_state", UP_TO_DATE);
    await act(async () => settling.resolve(UP_TO_DATE));
    await waitFor(() => expect(result.current.label).toBe("Play"));
    expect(result.current.busy).toBe(false);
  });

  test("shows Stop for a game that runs and Play once it is told to have ended", async () => {
    const { result } = start({
      commands: {
        pack_state: UP_TO_DATE,
        game_status: true,
        game_running: "pack",
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Stop"));

    await act(() => emit("game-running", "pack"));
    expect(result.current.label).toBe("Stop");
    await act(() => emit("game-running", null));

    expect(result.current.label).toBe("Play");
    expect(result.current.playing).toBe(false);
  });
});

describe("useMainAction for another pack", () => {
  test("keeps Play while a newer version waits on the Versions tab", async () => {
    const { result } = start({
      ours: false,
      commands: { pack_state: { ...UP_TO_DATE, behind: true } },
    });

    await waitFor(() => expect(result.current.checked).toBe(true));

    expect(result.current.label).toBe("Play");
    expect(result.current.behind).toBe(true);
    expect(result.current.summary).toBe("Update available");
  });

  test("installs whatever the membership", async () => {
    const { result } = start({
      ours: false,
      membership: "not-a-member",
      commands: { pack_state: NOT_INSTALLED },
    });

    await waitFor(() => expect(result.current.checked).toBe(true));

    expect(result.current.refusal).toBeNull();
    expect(result.current.label).toBe("Install");
  });
});

describe("useMainAction when another instance is opened", () => {
  test("leaves a running install with the instance it was started for", async () => {
    const install = deferred<{ replaced: [] }>();
    const states = { pack: NOT_INSTALLED, other: OTHER_OUTDATED };
    let open = "pack";
    const { result, rerender, backend, onFinished } = start({
      instance: () => open,
      commands: {
        pack_state: stateOf(states),
        install_start: () => install.promise,
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );

    open = "other";
    rerender();

    expect(result.current.busy).toBe(false);
    await waitFor(() => expect(result.current.checked).toBe(true));
    expect(result.current.label).toBe("Update");
    expect(result.current.progress).toBeNull();

    states.pack = UP_TO_DATE;
    await act(async () => install.resolve({ replaced: [] }));
    await waitFor(() =>
      expect(onFinished).toHaveBeenCalledWith({
        purpose: "install",
        version: "1.3.4",
        replaced: [],
      }),
    );
    await calm();

    expect(result.current.label).toBe("Update");
    expect(result.current.installed).toBe("1.3.3");
    expect(result.current.checked).toBe(true);
    expect(result.current.busy).toBe(false);
  });

  test("leaves a running game, and its crash, with the instance it was started for", async () => {
    const game = deferred<GameExit>();
    const states = { pack: UP_TO_DATE, other: OTHER_OUTDATED };
    let open = "pack";
    const { result, rerender } = start({
      instance: () => open,
      commands: {
        pack_state: stateOf(states),
        install_start: { replaced: [] },
        game_start: () => game.promise,
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    act(() => result.current.run());
    await waitFor(() => expect(result.current.label).toBe("Stop"));

    open = "other";
    rerender();

    expect(result.current.playing).toBe(false);
    await waitFor(() => expect(result.current.checked).toBe(true));
    expect(result.current.label).toBe("Update");

    await act(async () =>
      game.resolve({
        ...CLEAN_EXIT,
        end: { kind: "crashed", code: 1, cause: null },
      }),
    );
    await calm();

    expect(result.current.outcome).toBeNull();
    expect(result.current.label).toBe("Update");
  });

  test("starts the game it was asked for after the check, without showing it on the instance opened since", async () => {
    const verified = deferred<{ replaced: [] }>();
    const game = deferred<GameExit>();
    const states = { pack: UP_TO_DATE, other: OTHER_OUTDATED };
    let open = "pack";
    const { result, rerender, backend } = start({
      instance: () => open,
      commands: {
        pack_state: stateOf(states),
        install_start: () => verified.promise,
        game_start: () => game.promise,
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );

    open = "other";
    rerender();
    await waitFor(() => expect(result.current.checked).toBe(true));
    await act(async () => verified.resolve({ replaced: [] }));

    await waitFor(() => expect(backend.argsOf("game_start")).toHaveLength(1));
    expect(backend.argsOf("game_start")[0]).toMatchObject({ instance: "pack" });
    await calm();
    expect(result.current.playing).toBe(false);
    expect(result.current.label).toBe("Update");
    await act(async () => game.resolve(CLEAN_EXIT));
  });

  test("joins the install of an instance it comes back to, and reports its end once", async () => {
    const install = deferred<{ replaced: [] }>();
    const states = { pack: NOT_INSTALLED, other: OTHER_OUTDATED };
    let open = "pack";
    const { result, rerender, backend, onFinished } = start({
      instance: () => open,
      commands: {
        pack_state: stateOf(states),
        install_start: () => install.promise,
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );
    open = "other";
    rerender();
    await waitFor(() => expect(result.current.label).toBe("Update"));

    backend.answer("install_status", ({ instance }: Args) =>
      instance === "pack" ? DOWNLOADING : IDLE_STATUS,
    );
    open = "pack";
    rerender();

    await waitFor(() => expect(result.current.label).toBe("Installing"));
    await waitFor(() => expect(result.current.progress?.done).toBe(40));

    states.pack = UP_TO_DATE;
    backend.answer("install_status", ENDED);
    await act(async () => install.resolve({ replaced: [] }));
    await act(() =>
      emit("install-status", { instance: "pack", status: ENDED }),
    );

    await waitFor(() => expect(result.current.label).toBe("Play"));
    expect(result.current.busy).toBe(false);
    expect(onFinished).toHaveBeenCalledTimes(1);
  });

  test("does not take the answer of a check that was asked for the instance before", async () => {
    const slow = deferred<PackState>();
    let open = "pack";
    const { result, rerender } = start({
      instance: () => open,
      commands: {
        pack_state: ({ instance }: Args) =>
          instance === "pack" ? slow.promise : OTHER_OUTDATED,
      },
    });

    open = "other";
    rerender();
    await waitFor(() => expect(result.current.checked).toBe(true));
    await act(async () => slow.resolve(NOT_INSTALLED));
    await calm();

    expect(result.current.label).toBe("Update");
    expect(result.current.installed).toBe("1.3.3");
    expect(result.current.checked).toBe(true);
  });

  test("names the instance that was removed", async () => {
    const { result, onGone } = start({
      commands: { pack_state: UP_TO_DATE, pack_remove: null },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.remove());

    await waitFor(() => expect(onGone).toHaveBeenCalledWith("pack"));
  });
});

describe("useMainAction commands", () => {
  test("install puts the picked release in place and reports it", async () => {
    const { result, backend, onFinished } = start({
      commands: { pack_state: UP_TO_DATE, install_release: NOTHING_REPLACED },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    backend.answer("pack_state", KEPT_OLDER);

    act(() => result.current.install("1.3.3"));

    expect(result.current.label).toBe("Installing");
    await waitFor(() => expect(result.current.summary).toBe("Kept on 1.3.3"));
    expect(backend.argsOf("install_release")).toEqual([
      expect.objectContaining({ instance: "pack", version: "1.3.3" }),
    ]);
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "install",
      version: "1.3.3",
      replaced: [],
    });
    expect(result.current.busy).toBe(false);
  });

  test("update installs the newest release and reports it as an update", async () => {
    const { result, backend, onFinished } = start({
      commands: { pack_state: OTHER_OUTDATED, install_newest: REPLACED },
    });
    await waitFor(() => expect(result.current.label).toBe("Update"));
    backend.answer("pack_state", UP_TO_DATE);

    act(() => result.current.update());

    expect(result.current.label).toBe("Updating");
    await waitFor(() => expect(result.current.label).toBe("Play"));
    expect(backend.argsOf("install_newest")).toHaveLength(1);
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "update",
      version: "1.3.4",
      replaced: ["Sodium"],
    });
  });

  test("repair checks the files and reports what the pack put back", async () => {
    const { result, backend, onFinished } = start({
      commands: { pack_state: UP_TO_DATE, install_repair: REPLACED },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.repair());

    expect(result.current.label).toBe("Repairing");
    await waitFor(() => expect(result.current.busy).toBe(false));
    expect(backend.argsOf("install_repair")).toHaveLength(1);
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "repair",
      version: "1.3.4",
      replaced: ["Sodium"],
    });
  });

  test("remove takes the instance away, tells who listens and counts it", async () => {
    const { result, onGone, onFinished } = start({
      commands: { pack_state: UP_TO_DATE, pack_remove: null },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.remove());

    expect(result.current.label).toBe("Removing");
    await waitFor(() => expect(result.current.removals).toBe(1));
    expect(onGone).toHaveBeenCalledWith("pack");
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "remove",
      version: null,
      replaced: [],
    });
    expect(result.current.busy).toBe(false);
  });

  test("cancel asks for the run to stop, and a cancelled run ends without a failure", async () => {
    const stopped = deferred<void>();
    const { result, backend } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_cancel: true,
        install_start: () =>
          stopped.promise.then(() =>
            Promise.reject({ kind: "cancelled", message: "Cancelled." }),
          ),
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );

    act(() => result.current.cancel());

    await waitFor(() =>
      expect(backend.argsOf("install_cancel")).toEqual([
        expect.objectContaining({ instance: "pack" }),
      ]),
    );
    await act(async () => stopped.resolve());
    await waitFor(() => expect(result.current.label).toBe("Install"));
    expect(result.current.outcome).toBeNull();
  });

  test("tells the player when a cancel did not reach the run", async () => {
    const lost = { kind: "unknown-instance", message: "It is gone." };
    const running = deferred<void>();
    const { result, backend } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_cancel: fails(lost),
        install_start: () => running.promise.then(() => NOTHING_REPLACED),
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );

    act(() => result.current.cancel());

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(lost));
    await act(async () => running.resolve());
    await waitFor(() => expect(result.current.busy).toBe(false));
  });

  test("launch starts the game quietly on the server it was asked for", async () => {
    const game = deferred<GameExit>();
    const { result, backend } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: NOTHING_REPLACED,
        game_start: () => game.promise,
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.launch("play.example.org", null));

    await waitFor(() => expect(result.current.label).toBe("Stop"));
    expect(backend.argsOf("game_start")).toEqual([
      expect.objectContaining({
        instance: "pack",
        server: "play.example.org",
        world: null,
        quiet: true,
      }),
    ]);
    await act(async () => game.resolve(CLEAN_EXIT));
  });

  test("launch installs what is missing first and then starts the game", async () => {
    const game = deferred<GameExit>();
    const states = { pack: NOT_INSTALLED };
    const { result, backend, onFinished } = start({
      commands: {
        pack_state: stateOf(states),
        install_start: () => {
          states.pack = UP_TO_DATE;
          return NOTHING_REPLACED;
        },
        game_start: () => game.promise,
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));

    act(() => result.current.launch(null, "New World"));

    await waitFor(() => expect(result.current.label).toBe("Stop"));
    expect(onFinished).toHaveBeenCalledWith({
      purpose: "install",
      version: "1.3.4",
      replaced: [],
    });
    expect(backend.argsOf("game_start")[0]).toMatchObject({
      world: "New World",
      quiet: true,
    });
    await act(async () => game.resolve(CLEAN_EXIT));
  });

  test("playWorld starts the game in that world", async () => {
    const game = deferred<GameExit>();
    const { result, backend } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: NOTHING_REPLACED,
        game_start: () => game.promise,
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.playWorld("New World"));

    await waitFor(() => expect(result.current.label).toBe("Stop"));
    expect(backend.argsOf("game_start")).toEqual([
      expect.objectContaining({
        server: null,
        world: "New World",
        quiet: false,
      }),
    ]);
    await act(async () => game.resolve(CLEAN_EXIT));
  });

  test("join starts the game on a server without checking the files", async () => {
    const game = deferred<GameExit>();
    const { result, backend } = start({
      commands: { pack_state: UP_TO_DATE, game_start: () => game.promise },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.join("play.example.org"));

    expect(result.current.label).toBe("Stop");
    await waitFor(() => expect(backend.argsOf("game_start")).toHaveLength(1));
    expect(backend.argsOf("game_start")[0]).toMatchObject({
      server: "play.example.org",
      world: null,
      quiet: false,
    });
    expect(backend.argsOf("install_start")).toHaveLength(0);
    await act(async () => game.resolve(CLEAN_EXIT));
    expect(result.current.label).toBe("Play");
  });

  test("joinContent follows a content download without locking the content", async () => {
    const { result, backend } = start({ commands: { pack_state: UP_TO_DATE } });
    await waitFor(() => expect(result.current.checked).toBe(true));
    await waitFor(() => expect(result.current.settled).toBe(true));

    act(() => result.current.joinContent());

    expect(result.current.label).toBe("Installing");
    expect(result.current.contentLocked).toBe(false);
    await waitFor(() =>
      expect(backend.argsOf("install_status").length).toBeGreaterThan(1),
    );
    await act(() =>
      emit("install-status", { instance: "pack", status: DOWNLOADING }),
    );
    expect(result.current.progress?.done).toBe(40);
    await act(() =>
      emit("install-status", { instance: "pack", status: ENDED }),
    );

    await waitFor(() => expect(result.current.busy).toBe(false));
    expect(result.current.label).toBe("Play");
  });
});

describe("useMainAction after a failure", () => {
  test("tries the main action again", async () => {
    const { result, backend } = start({
      commands: { pack_state: NOT_INSTALLED, install_start: fails(OFFLINE) },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({ retry: "action" }),
    );
    backend.answer("install_start", NOTHING_REPLACED);
    backend.answer("pack_state", UP_TO_DATE);

    act(() => result.current.retry());

    expect(result.current.outcome).toBeNull();
    await waitFor(() => expect(result.current.label).toBe("Play"));
    expect(backend.argsOf("install_start")).toHaveLength(2);
  });

  test("tries the release that was picked again", async () => {
    const { result, backend } = start({
      commands: { pack_state: UP_TO_DATE, install_release: fails(OFFLINE) },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    const asked = backend.argsOf("pack_state").length;
    act(() => result.current.install("1.3.3"));
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({
        message: "Offline.",
        retry: "release",
      }),
    );
    expect(result.current.busy).toBe(false);
    expect(backend.argsOf("pack_state")).toHaveLength(asked + 1);
    backend.answer("install_release", NOTHING_REPLACED);

    act(() => result.current.retry());

    await waitFor(() => expect(result.current.busy).toBe(false));
    expect(result.current.outcome).toBeNull();
    expect(
      backend.argsOf("install_release").map((args) => args.version),
    ).toEqual(["1.3.3", "1.3.3"]);
  });

  test("tries the repair again", async () => {
    const { result, backend } = start({
      commands: { pack_state: UP_TO_DATE, install_repair: fails(OFFLINE) },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    const asked = backend.argsOf("pack_state").length;
    act(() => result.current.repair());
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({ retry: "repair" }),
    );
    expect(backend.argsOf("pack_state")).toHaveLength(asked);
    backend.answer("install_repair", NOTHING_REPLACED);

    act(() => result.current.retry());

    await waitFor(() => expect(result.current.busy).toBe(false));
    expect(result.current.outcome).toBeNull();
    expect(backend.argsOf("install_repair")).toHaveLength(2);
  });

  test("tries a removal that stopped half way again", async () => {
    const { result, backend, onGone } = start({
      commands: {
        pack_state: UP_TO_DATE,
        pack_remove: fails({ kind: "remove", message: "A file is in use." }),
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    act(() => result.current.remove());
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({ retry: "remove" }),
    );
    expect(onGone).not.toHaveBeenCalled();
    backend.answer("pack_remove", null);

    act(() => result.current.retry());

    await waitFor(() => expect(onGone).toHaveBeenCalledWith("pack"));
    expect(backend.argsOf("pack_remove")).toHaveLength(2);
    await waitFor(() => expect(result.current.removals).toBe(2));
  });

  test("checks the instance again after a removal that did not start", async () => {
    const { result, backend } = start({
      commands: {
        pack_state: UP_TO_DATE,
        pack_remove: fails({ kind: "game-running", message: "Still open." }),
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    act(() => result.current.remove());
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({
        message: "Still open.",
        retry: "check",
      }),
    );
    const asked = backend.argsOf("pack_state").length;

    act(() => result.current.retry());

    expect(result.current.outcome).toBeNull();
    await waitFor(() =>
      expect(backend.argsOf("pack_state").length).toBeGreaterThan(asked),
    );
    expect(backend.argsOf("pack_remove")).toHaveLength(1);
  });

  test("checks an instance that could not be read again", async () => {
    const { result, backend } = start({
      commands: { pack_state: fails(OFFLINE) },
    });
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({ retry: "check" }),
    );
    expect(result.current.checked).toBe(false);
    backend.answer("pack_state", UP_TO_DATE);

    act(() => result.current.retry());

    expect(result.current.outcome).toBeNull();
    await waitFor(() => expect(result.current.checked).toBe(true));
    expect(result.current.label).toBe("Play");
  });

  test("starts what a failed hook stopped again, in the same world", async () => {
    const game = deferred<GameExit>();
    const failure: HookFailure = {
      hook: "pre-launch",
      problem: "Exit 1",
      output: "",
    };
    const hooked: GameFailure = { kind: "hook", message: "x", hook: failure };
    const { result, backend } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: NOTHING_REPLACED,
        game_start: fails(hooked),
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    act(() => result.current.playWorld("New World"));
    await waitFor(() =>
      expect(result.current.outcome).toEqual({ kind: "hook", failure }),
    );
    expect(result.current.label).toBe("Play");
    backend.answer("game_start", () => game.promise);

    act(() => result.current.retry());

    await waitFor(() => expect(result.current.label).toBe("Stop"));
    expect(backend.argsOf("game_start").map((args) => args.world)).toEqual([
      "New World",
      "New World",
    ]);
    await act(async () => game.resolve(CLEAN_EXIT));
  });

  test("leaves nothing to try again after a crash", async () => {
    const crashed: GameExit = {
      ...CLEAN_EXIT,
      end: { kind: "crashed", code: 1, cause: null },
    };
    const { result, backend } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: NOTHING_REPLACED,
        game_start: crashed,
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));
    act(() => result.current.run());
    await waitFor(() =>
      expect(result.current.outcome).toMatchObject({ kind: "crashed" }),
    );

    act(() => result.current.retry());
    await calm();

    expect(backend.argsOf("game_start")).toHaveLength(1);
    expect(result.current.outcome).toMatchObject({ kind: "crashed" });
  });

  test("hands a session that ran out to the sign-in and shows no failure", async () => {
    const { result, onRefused } = start({
      commands: {
        pack_state: NOT_INSTALLED,
        install_start: fails({ kind: "signed-out", message: "Sign in again." }),
      },
    });
    await waitFor(() => expect(result.current.label).toBe("Install"));

    act(() => result.current.run());

    await waitFor(() =>
      expect(onRefused).toHaveBeenCalledWith({
        kind: "session-expired",
        message: "Sign in again.",
      }),
    );
    await waitFor(() => expect(result.current.label).toBe("Install"));
    expect(result.current.outcome).toBeNull();
  });

  test("joins a game that turns out to run already", async () => {
    const { result } = start({
      commands: {
        pack_state: UP_TO_DATE,
        install_start: NOTHING_REPLACED,
        game_start: fails({ kind: "already-running", message: "x" }),
        game_running: "pack",
      },
    });
    await waitFor(() => expect(result.current.checked).toBe(true));

    act(() => result.current.run());

    await waitFor(() => expect(result.current.label).toBe("Stop"));
    expect(result.current.outcome).toBeNull();
    await act(() => emit("game-running", null));
    expect(result.current.label).toBe("Play");
  });
});

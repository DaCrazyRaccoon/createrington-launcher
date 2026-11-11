import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Membership } from "@/lib/auth";
import type { GameExit } from "@/lib/game";
import type { InstallStatus, PackState, ReleaseGame } from "@/lib/install";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useMainAction } from "./use-main-action";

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
  crashed: false,
  stopped: false,
  code: 0,
  cause: null,
  postExit: null,
  backups: null,
};

interface Setup {
  ours?: boolean;
  membership?: Membership;
  commands?: Commands;
}

function start({ ours = true, membership = "member", commands = {} }: Setup) {
  const onFinished = vi.fn();
  const rendered = renderHookWith(
    () =>
      useMainAction(
        "pack",
        ours,
        membership,
        true,
        () => undefined,
        () => Promise.resolve(),
        onFinished,
        () => undefined,
        () => undefined,
      ),
    {
      install_status: IDLE_STATUS,
      game_status: false,
      ...commands,
    },
  );
  return { ...rendered, onFinished };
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

import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import { showFailure } from "@/lib/toasts";
import { renderHookWith } from "@/test/render";
import type { OwnedInstanceState } from "@/screens/hooks/use-instance-state";
import {
  usePendingRequests,
  type PendingJoin,
  type PendingRun,
} from "./use-pending-requests";
import type { LaunchRequest } from "@/lib/shortcuts";

vi.mock("@/lib/toasts", () => ({ showFailure: vi.fn() }));

type Pending =
  | ({ kind: "join" } & PendingJoin)
  | ({ kind: "run" } & PendingRun)
  | ({ kind: "launch" } & LaunchRequest);

interface Setup {
  pending: Pending | null;
  action?: Partial<MainAction>;
  playing?: string | null;
}

function start(setup: Setup) {
  let now = setup;
  const run = vi.fn();
  const join = vi.fn();
  const launch = vi.fn();
  const go = vi.fn();
  const onDone = vi.fn();
  const onReady = vi.fn();
  const rendered = renderHookWith(
    () => {
      const action = {
        ready: true,
        settled: true,
        checked: true,
        busy: false,
        playing: false,
        action: "play",
        outcome: null,
        run,
        join,
        launch,
        ...now.action,
      } as MainAction;
      const pending = now.pending;
      usePendingRequests({
        state: {
          action,
          latest: { current: action },
          instance: { id: "pack" },
          library: { playing: now.playing ?? null },
        } as unknown as OwnedInstanceState,
        go,
        pendingJoin: pending?.kind === "join" ? pending : null,
        pendingRun: pending?.kind === "run" ? pending : null,
        pendingLaunch: pending?.kind === "launch" ? pending : null,
        onJoined: onDone,
        onRan: onDone,
        onLaunched: onDone,
        onReady,
      });
    },
    { window_show: null },
  );
  const change = (next: Partial<Setup>) => {
    now = { ...now, ...next };
    rendered.rerender();
  };
  return { ...rendered, change, run, join, launch, go, onDone, onReady };
}

const RUN: Pending = { kind: "run", instance: "pack", intent: "run" };
const JOIN: Pending = {
  kind: "join",
  instance: "pack",
  server: "play.example",
};
const LAUNCH: Pending = {
  kind: "launch",
  instance: "pack",
  server: "play.example",
  world: null,
};

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("usePendingRequests", () => {
  test("says when the main screen is ready to be shown", () => {
    const { onReady, change } = start({
      pending: null,
      action: { ready: false },
    });
    expect(onReady).not.toHaveBeenCalled();

    change({ action: { ready: true } });

    expect(onReady).toHaveBeenCalledWith(true);
  });

  test("runs an instance that was opened to be run, once it is checked", () => {
    const { run, onDone, change } = start({
      pending: RUN,
      action: { checked: false },
    });
    expect(onDone).not.toHaveBeenCalled();

    change({ action: {} });

    expect(onDone).toHaveBeenCalledOnce();
    expect(run).toHaveBeenCalledOnce();
  });

  test("only opens an instance that was to be installed and already is", () => {
    const { run, onDone } = start({ pending: { ...RUN, intent: "install" } });

    expect(onDone).toHaveBeenCalledOnce();
    expect(run).not.toHaveBeenCalled();
  });

  test("installs an instance that was opened to be installed", () => {
    const { run, onDone } = start({
      pending: { ...RUN, intent: "install" },
      action: { action: "install" },
    });

    expect(onDone).toHaveBeenCalledOnce();
    expect(run).toHaveBeenCalledOnce();
  });

  test("leaves a request for another instance alone", () => {
    const { run, join, launch, onDone } = start({
      pending: { ...RUN, instance: "other" },
    });

    expect(onDone).not.toHaveBeenCalled();
    expect(
      [run, join, launch].some((command) => command.mock.calls.length),
    ).toBe(false);
  });

  test("joins the server once nothing runs, without waiting for the check", () => {
    const { join, onDone, change } = start({
      pending: JOIN,
      action: { busy: true, checked: false },
    });
    expect(join).not.toHaveBeenCalled();

    change({ action: { checked: false } });

    expect(onDone).toHaveBeenCalledOnce();
    expect(join).toHaveBeenCalledWith("play.example");
  });

  test("starts what a shortcut asked for on the overview", () => {
    const { launch, go, onDone, backend } = start({ pending: LAUNCH });

    expect(onDone).toHaveBeenCalledOnce();
    expect(go).toHaveBeenCalledWith("overview");
    expect(launch).toHaveBeenCalledWith("play.example", null);
    expect(backend.argsOf("window_show")).toHaveLength(0);
  });

  test("only opens the instance of a shortcut whose game already runs", () => {
    const { launch, go, onDone } = start({
      pending: LAUNCH,
      action: { playing: true, busy: true },
      playing: "pack",
    });

    expect(onDone).toHaveBeenCalledOnce();
    expect(go).toHaveBeenCalledWith("overview");
    expect(launch).not.toHaveBeenCalled();
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("says that another instance is being played and shows the window", async () => {
    const { launch, onDone, backend } = start({
      pending: LAUNCH,
      playing: "other",
    });

    expect(onDone).toHaveBeenCalledOnce();
    expect(launch).not.toHaveBeenCalled();
    expect(showFailure).toHaveBeenCalledWith({
      kind: "game-running",
      message: "Another instance is being played.",
    });
    await waitFor(() => expect(backend.argsOf("window_show")).toHaveLength(1));
  });

  test("shows the window when the instance of a shortcut could not be checked", async () => {
    const { launch, go, onDone, backend } = start({
      pending: LAUNCH,
      action: {
        checked: false,
        outcome: {
          kind: "failed",
          message: "Offline.",
          retry: "check",
          manual: [],
          retryAt: null,
        },
      },
    });

    expect(onDone).toHaveBeenCalledOnce();
    expect(go).toHaveBeenCalledWith("overview");
    expect(launch).not.toHaveBeenCalled();
    await waitFor(() => expect(backend.argsOf("window_show")).toHaveLength(1));
  });

  test("shows the window when a quiet start ends in a failure before the game is up", async () => {
    const { launch, change, backend } = start({ pending: LAUNCH });
    expect(launch).toHaveBeenCalledOnce();
    change({ pending: null, action: { busy: true } });
    expect(backend.argsOf("window_show")).toHaveLength(0);

    change({ action: {} });

    await waitFor(() => expect(backend.argsOf("window_show")).toHaveLength(1));
  });

  test("keeps the window away after a quiet start whose game ran and closed", async () => {
    const { change, backend } = start({ pending: LAUNCH });
    change({ pending: null, action: { busy: true, playing: true } });

    change({ action: {} });
    await new Promise<void>((done) => setTimeout(done, 20));

    expect(backend.argsOf("window_show")).toHaveLength(0);
  });
});

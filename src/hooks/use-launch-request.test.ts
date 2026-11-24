import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LaunchRequest } from "@/lib/shortcuts";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useLaunchRequest } from "./use-launch-request";

const REQUEST: LaunchRequest = {
  instance: "first",
  server: "play.createrington.com",
  world: null,
};

const LATER: LaunchRequest = { instance: "second", server: null, world: "New" };

function start(commands: Commands, ready: boolean, needsPlayer = false) {
  const shown = { ready, needsPlayer, onLaunch: vi.fn() };
  const rendered = renderHookWith(() => useLaunchRequest({ ...shown }), {
    window_show: null,
    ...commands,
  });
  return {
    ...rendered,
    shown,
    show: (next: Partial<typeof shown>) => {
      Object.assign(shown, next);
      rendered.rerender();
    },
  };
}

async function taken(backend: { argsOf: (command: string) => unknown[] }) {
  await waitFor(() =>
    expect(backend.argsOf("launch_request_take")).not.toHaveLength(0),
  );
  await act(async () => undefined);
}

describe("useLaunchRequest", () => {
  test("launches what a shortcut asked for once the launcher is ready", async () => {
    const { shown, backend } = start({ launch_request_take: REQUEST }, true);

    await waitFor(() => expect(shown.onLaunch).toHaveBeenCalledWith(REQUEST));

    expect(shown.onLaunch).toHaveBeenCalledTimes(1);
    expect(backend.argsOf("window_show")).toHaveLength(0);
  });

  test("launches nothing when no shortcut asked", async () => {
    const { shown, backend } = start({ launch_request_take: null }, true);

    await taken(backend);

    expect(shown.onLaunch).not.toHaveBeenCalled();
  });

  test("holds the request until the launcher is ready, and hands it to the newest handler", async () => {
    const { shown, backend, show } = start(
      { launch_request_take: REQUEST },
      false,
    );
    await taken(backend);
    const first = shown.onLaunch;
    expect(first).not.toHaveBeenCalled();
    expect(backend.argsOf("window_show")).toHaveLength(0);

    const newest = vi.fn();
    show({ ready: true, onLaunch: newest });

    expect(newest).toHaveBeenCalledWith(REQUEST);
    expect(first).not.toHaveBeenCalled();
  });

  test("brings the window up when the request needs the player first", async () => {
    const { shown, backend } = start(
      { launch_request_take: REQUEST },
      false,
      true,
    );

    await waitFor(() => expect(backend.argsOf("window_show")).toHaveLength(1));

    expect(shown.onLaunch).not.toHaveBeenCalled();
  });

  test("launches a request once, whatever is rendered after", async () => {
    const { shown, show } = start({ launch_request_take: REQUEST }, true);
    await waitFor(() => expect(shown.onLaunch).toHaveBeenCalledTimes(1));

    show({ ready: false });
    show({ ready: true });

    expect(shown.onLaunch).toHaveBeenCalledTimes(1);
  });

  test("takes the next request when a shortcut is used while the launcher runs", async () => {
    const { shown, backend } = start({ launch_request_take: null }, true);
    await taken(backend);

    backend.answer("launch_request_take", LATER);
    await act(() => emit("launch-request", null));

    await waitFor(() => expect(shown.onLaunch).toHaveBeenCalledWith(LATER));
  });

  test("launches nothing when the request cannot be taken", async () => {
    const { shown, backend } = start(
      { launch_request_take: fails({ kind: "disk", message: "Unreadable" }) },
      true,
    );

    await taken(backend);

    expect(shown.onLaunch).not.toHaveBeenCalled();
  });
});

import { emit } from "@tauri-apps/api/event";
import { afterEach, describe, expect, test, vi } from "vitest";
import { fails, mockBackend, resetBackend } from "@/test/backend";
import { followCloseRequests, onCloseRequested } from "./window";

const DESTROY = "plugin:window|destroy";
const HIDE = "window_hide_for_game";
const GONE = { kind: "io", message: "The launcher did not answer." };

let stop: () => void = () => undefined;

function start(hide: unknown) {
  const backend = mockBackend({ [DESTROY]: null, [HIDE]: hide });
  stop = followCloseRequests();
  return backend;
}

async function requestClose() {
  await Promise.resolve();
  await emit("tauri://close-requested", null);
  await new Promise((done) => setTimeout(done, 20));
}

afterEach(async () => {
  stop();
  await Promise.resolve();
  resetBackend();
});

describe("a request to close the window", () => {
  test("closes the window when no game runs", async () => {
    const backend = start(false);

    await requestClose();

    await vi.waitFor(() => expect(backend.argsOf(DESTROY)).toHaveLength(1));
    expect(backend.argsOf(HIDE)).toHaveLength(1);
  });

  test("leaves the window to the launcher when it was hidden for a running game", async () => {
    const backend = start(true);

    await requestClose();

    await vi.waitFor(() => expect(backend.argsOf(HIDE)).toHaveLength(1));
    await requestClose();
    expect(backend.argsOf(HIDE)).toHaveLength(2);
    expect(backend.argsOf(DESTROY)).toHaveLength(0);
  });

  test("closes the window when the launcher cannot be asked", async () => {
    const backend = start(fails(GONE));

    await requestClose();

    await vi.waitFor(() => expect(backend.argsOf(DESTROY)).toHaveLength(1));
  });

  test("keeps the window while something refuses, and does not ask about the game", async () => {
    const backend = start(true);
    const refuses = vi.fn(() => true);
    const letGo = onCloseRequested(refuses);

    await requestClose();

    await vi.waitFor(() => expect(refuses).toHaveBeenCalledTimes(1));
    expect(backend.argsOf(HIDE)).toHaveLength(0);
    expect(backend.argsOf(DESTROY)).toHaveLength(0);

    letGo();
    backend.answer(HIDE, false);
    await requestClose();

    await vi.waitFor(() => expect(backend.argsOf(DESTROY)).toHaveLength(1));
    expect(refuses).toHaveBeenCalledTimes(1);
  });
});

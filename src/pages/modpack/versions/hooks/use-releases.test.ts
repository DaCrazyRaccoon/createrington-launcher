import { waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { PackRelease, PackReleases } from "@/lib/releases";
import { fails } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import type { InstallState } from "./use-install-rounds";
import { useReleases } from "./use-releases";

const IDLE: InstallState = {
  installed: "1.7.0",
  latest: "1.8.0",
  busy: false,
  playing: false,
};

function answerOf(...versions: string[]): PackReleases {
  return {
    releases: versions.map((version) => ({ version }) as PackRelease),
    pagination: { page: 1, limit: 10, total: versions.length, totalPages: 1 },
  };
}

function start(commands: Record<string, unknown>) {
  const given = { action: IDLE };
  const onRefused = vi.fn();
  const rendered = renderHookWith(
    () => useReleases("first", true, given.action, onRefused),
    commands,
  );
  return {
    ...rendered,
    onRefused,
    become(action: InstallState) {
      given.action = action;
      rendered.rerender();
    },
  };
}

describe("useReleases", () => {
  test("lists the first ten releases of the instance", async () => {
    const { result, backend } = start({
      pack_releases: answerOf("1.8.0", "1.7.0"),
    });

    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.releases.map((one) => one.version)).toEqual([
      "1.8.0",
      "1.7.0",
    ]);
    expect(result.current.pagination?.total).toBe(2);
    expect(backend.argsOf("pack_releases")).toEqual([
      { instance: "first", page: 0, limit: 10 },
    ]);
  });

  test("tells the session when the app says the player is signed out", async () => {
    const { result, onRefused } = start({
      pack_releases: fails({
        kind: "signed-out",
        message: "Sign in again to see the versions.",
      }),
    });

    await waitFor(() => expect(result.current.failed).toBe(true));

    expect(onRefused).toHaveBeenCalledWith({
      kind: "session-expired",
      message: "Sign in again to see the versions.",
    });
  });

  test("keeps another failure to itself", async () => {
    const { result, onRefused } = start({
      pack_releases: fails({ kind: "http", message: "No answer." }),
    });

    await waitFor(() => expect(result.current.failed).toBe(true));

    expect(onRefused).not.toHaveBeenCalled();
    expect(result.current.retryAt).toBeNull();
  });

  test("lists again once an install is over, not while it runs", async () => {
    const { result, backend, become } = start({
      pack_releases: answerOf("1.8.0", "1.7.0"),
    });
    await waitFor(() => expect(result.current.loading).toBe(false));

    become({ ...IDLE, busy: true });
    become({ ...IDLE, busy: true, installed: "1.8.0" });
    expect(backend.argsOf("pack_releases")).toHaveLength(1);

    become({ ...IDLE, installed: "1.8.0" });

    await waitFor(() =>
      expect(backend.argsOf("pack_releases")).toHaveLength(2),
    );
    expect(result.current.loading).toBe(false);
  });

  test("lists again when the installed version changes without any work", async () => {
    const { result, backend, become } = start({
      pack_releases: answerOf("1.8.0", "1.7.0"),
    });
    await waitFor(() => expect(result.current.loading).toBe(false));

    become({ ...IDLE, playing: true, busy: true });
    expect(backend.argsOf("pack_releases")).toHaveLength(1);

    become({ ...IDLE, latest: "1.9.0" });

    await waitFor(() =>
      expect(backend.argsOf("pack_releases")).toHaveLength(2),
    );
  });
});

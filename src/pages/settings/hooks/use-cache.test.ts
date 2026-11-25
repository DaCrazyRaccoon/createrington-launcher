import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { CacheUsage } from "@/lib/troubleshooting";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useCache } from "./use-cache";

const FULL: CacheUsage = {
  projects: 2_000_000,
  webview: 30_000_000,
  leftovers: 5_000_000,
  previews: 1_000_000,
  total: 38_000_000,
  webviewClearing: false,
};

const CLEARED: CacheUsage = {
  projects: 0,
  webview: 30_000_000,
  leftovers: 0,
  previews: 0,
  total: 30_000_000,
  webviewClearing: true,
};

const LOCKED = { kind: "io", message: "A file of the cache is in use." };

function start(commands: Commands = {}, open = true) {
  const shown = { open };
  const hook = renderHookWith(() => useCache(shown.open), {
    cache_usage: FULL,
    ...commands,
  });
  return {
    ...hook,
    open() {
      shown.open = true;
      hook.rerender();
    },
  };
}

describe("useCache", () => {
  test("measures the cache once Troubleshooting is open, and not before", async () => {
    const { result, backend, open } = start({}, false);
    await act(async () => undefined);
    expect(backend.argsOf("cache_usage")).toEqual([]);

    open();

    await waitFor(() => expect(result.current.usage).toEqual(FULL));
  });

  test("shows what clearing left, which the next opening starts from", async () => {
    const cleared = deferred<CacheUsage>();
    const first = start({ cache_clear: () => cleared.promise });
    await waitFor(() => expect(first.result.current.usage).toEqual(FULL));

    let done = Promise.resolve();
    act(() => {
      done = first.result.current.clear();
    });
    expect(first.result.current.clearing).toBe(true);
    await act(async () => {
      cleared.resolve(CLEARED);
      await done;
    });

    expect(first.result.current.clearing).toBe(false);
    expect(first.result.current.usage).toEqual(CLEARED);
    first.unmount();

    const measuring = deferred<CacheUsage>();
    const next = start({ cache_usage: () => measuring.promise });

    expect(next.result.current.usage).toEqual(CLEARED);
    await act(async () => measuring.resolve(FULL));
    expect(next.result.current.usage).toEqual(FULL);
  });

  test("hands a failed clear to its caller and keeps what was measured", async () => {
    const { result } = start({ cache_clear: fails(LOCKED) });
    await waitFor(() => expect(result.current.usage).toEqual(FULL));

    let failure: unknown = null;
    await act(async () => {
      await result.current.clear().catch((error: unknown) => {
        failure = error;
      });
    });

    expect(failure).toEqual(LOCKED);
    expect(result.current.clearing).toBe(false);
    expect(result.current.usage).toEqual(FULL);
  });
});

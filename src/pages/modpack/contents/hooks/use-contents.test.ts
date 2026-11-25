import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ContentRow, getContents } from "@/lib/contents";
import { deferred, fails, type Args } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useContents } from "./use-contents";

type ContentRows = Awaited<ReturnType<typeof getContents>>;

const IDLE = { installed: "1.3.4", busy: false, playing: false, removals: 0 };

function rowNamed(name: string): ContentRow {
  return { name, path: `mods/${name}.jar` } as unknown as ContentRow;
}

const CACHED = [rowNamed("sodium")];
const FRESH = [rowNamed("sodium"), rowNamed("iris")];

function refreshesAsked(calls: Args[]): unknown[] {
  return calls.map((call) => call.refresh);
}

describe("useContents", () => {
  test("shows the fresh rows after a list from an old cache", async () => {
    const refreshed = deferred<ContentRows>();
    const { result, backend } = renderHookWith(
      () => useContents("first", true, IDLE),
      {
        instance_contents: ({ refresh }: Args) =>
          refresh ? refreshed.promise : { items: CACHED, stale: true },
      },
    );
    await waitFor(() => expect(result.current.items).toEqual(CACHED));
    await waitFor(() =>
      expect(refreshesAsked(backend.argsOf("instance_contents"))).toEqual([
        false,
        true,
      ]),
    );

    await act(async () => refreshed.resolve({ items: FRESH, stale: false }));

    await waitFor(() => expect(result.current.items).toEqual(FRESH));
    expect(result.current.loading).toBe(false);
    expect(backend.argsOf("instance_contents")).toHaveLength(2);
  });

  test("asks once when the cache is not old", async () => {
    const { result, backend } = renderHookWith(
      () => useContents("first", true, IDLE),
      { instance_contents: { items: CACHED, stale: false } },
    );

    await waitFor(() => expect(result.current.items).toEqual(CACHED));

    expect(refreshesAsked(backend.argsOf("instance_contents"))).toEqual([
      false,
    ]);
  });

  test("keeps the rows of the cache when the refresh fails", async () => {
    const { result, backend } = renderHookWith(
      () => useContents("first", true, IDLE),
      {
        instance_contents: ({ refresh }: Args) =>
          refresh
            ? fails({ kind: "network", message: "Offline." })()
            : { items: CACHED, stale: true },
      },
    );

    await waitFor(() =>
      expect(backend.argsOf("instance_contents")).toHaveLength(2),
    );
    await act(async () => undefined);

    expect(result.current.items).toEqual(CACHED);
    expect(result.current.failed).toBe(false);
    expect(result.current.stale).toBe(false);
    expect(backend.argsOf("instance_contents")).toHaveLength(2);
  });

  test("says that the list failed and with what, and asks again on retry", async () => {
    const offline = { kind: "network", message: "Offline." };
    const { result, backend } = renderHookWith(
      () => useContents("first", true, IDLE),
      { instance_contents: fails(offline) },
    );

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.error).toEqual(offline);
    expect(result.current.loading).toBe(false);

    backend.answer("instance_contents", { items: CACHED, stale: false });
    act(() => result.current.retry());

    await waitFor(() => expect(result.current.items).toEqual(CACHED));
    expect(result.current.failed).toBe(false);
    expect(result.current.error).toBeNull();
  });

  test("drops a refresh that answers after another instance was opened", async () => {
    const refreshed = deferred<ContentRows>();
    const other = [rowNamed("lithium")];
    let instance = "first";
    const { result, rerender, backend } = renderHookWith(
      () => useContents(instance, true, IDLE),
      {
        instance_contents: ({ instance, refresh }: Args) => {
          if (instance === "second") return { items: other, stale: false };
          return refresh ? refreshed.promise : { items: CACHED, stale: true };
        },
      },
    );
    await waitFor(() =>
      expect(backend.argsOf("instance_contents")).toHaveLength(2),
    );

    instance = "second";
    rerender();
    await waitFor(() => expect(result.current.items).toEqual(other));
    await act(async () => refreshed.resolve({ items: FRESH, stale: false }));

    expect(result.current.items).toEqual(other);
  });
});

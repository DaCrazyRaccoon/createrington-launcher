import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ContentRow, ContentUpdateRow } from "@/lib/contents";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import type { Contents } from "./use-contents";
import { useContentUpdates } from "./use-content-updates";

const SODIUM = {
  name: "sodium",
  path: "mods/sodium.jar",
} as unknown as ContentRow;

const NEWER = {
  path: "mods/sodium.jar",
  fileName: "sodium-2.jar",
} as unknown as ContentUpdateRow;

const LISTED: Contents = {
  items: [SODIUM],
  twins: new Set(),
  loading: false,
  failed: false,
  error: null,
  stale: false,
  retry: () => undefined,
  reload: () => undefined,
};

const BUSY = { kind: "rate-limited", message: "CurseForge is busy." };

function start(commands: Commands, managed = true) {
  const given = { instance: "pack" };
  const rendered = renderHookWith(
    () =>
      useContentUpdates({
        instance: given.instance,
        managed,
        wanted: true,
        contents: LISTED,
        eager: false,
      }),
    commands,
  );
  return {
    ...rendered,
    open(next: string) {
      given.instance = next;
      rendered.rerender();
    },
  };
}

describe("useContentUpdates", () => {
  test("names the update of each file that has one", async () => {
    const { result } = start({
      content_updates: { updates: [NEWER], stale: false },
    });

    await waitFor(() => expect(result.current.byPath.size).toBe(1));
    expect([...result.current.byPath.values()]).toEqual([NEWER]);
    expect(result.current.failed).toBe(false);
    expect(result.current.error).toBeNull();
  });

  test("says that the check failed and with what, and checks again on retry", async () => {
    const { result, backend } = start({ content_updates: fails(BUSY) });

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.error).toEqual(BUSY);
    expect(result.current.byPath.size).toBe(0);

    backend.answer("content_updates", { updates: [NEWER], stale: false });
    act(() => result.current.retry());

    expect(result.current.failed).toBe(false);
    await waitFor(() => expect(result.current.byPath.size).toBe(1));
    expect(result.current.failed).toBe(false);
    expect(backend.argsOf("content_updates")).toHaveLength(2);
  });

  test("forgets a failed check once another instance is open", async () => {
    const { result, backend, open } = start({ content_updates: fails(BUSY) });
    await waitFor(() => expect(result.current.failed).toBe(true));

    backend.answer("content_updates", { updates: [], stale: false });
    open("other");

    expect(result.current.failed).toBe(false);
    await waitFor(() =>
      expect(backend.argsOf("content_updates")).toHaveLength(2),
    );
    await act(() => Promise.resolve());
    expect(result.current.failed).toBe(false);
  });

  test("checks nothing and reports nothing for an instance whose content is not managed", async () => {
    const { result, backend } = start({ content_updates: fails(BUSY) }, false);

    await act(() => Promise.resolve());

    expect(backend.argsOf("content_updates")).toHaveLength(0);
    expect(result.current.failed).toBe(false);
    expect(result.current.byPath.size).toBe(0);
  });
});

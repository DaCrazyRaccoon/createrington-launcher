import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ContentPlan, ContentRow } from "@/lib/contents";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useContentActions } from "./use-content-actions";
import type { Contents } from "./use-contents";

const SODIUM = {
  name: "sodium",
  title: "Sodium",
  path: "mods/sodium.jar",
  folder: "mods",
  enabled: true,
  iconUrl: null,
  logoUrl: null,
  origin: { kind: "custom" },
} as unknown as ContentRow;

const KEY = "mods/sodium.jar";

const NEWER = {
  source: "modrinth",
  fileId: "8DKvKj0A",
  fileName: "sodium-0.6.1.jar",
} as const;

const MANUAL_PLAN = {
  file: { download: { servedBy: "manual", url: null } },
} as unknown as ContentPlan;

const SERVED_PLAN = {
  file: { download: { servedBy: "modrinth", url: "https://cdn/sodium.jar" } },
} as unknown as ContentPlan;

const REFUSED = {
  kind: "content-manual",
  message: "The file has to be downloaded by hand.",
};

function listOf(items: ContentRow[], more: Partial<Contents> = {}): Contents {
  return {
    items,
    twins: new Set(),
    loading: false,
    failed: false,
    error: null,
    stale: false,
    retry: () => undefined,
    reload: () => undefined,
    ...more,
  };
}

function renderActions(commands: Commands) {
  const reload = vi.fn();
  const onDownloadStart = vi.fn();
  const first = [SODIUM];
  const shown = { instance: "pack", contents: listOf(first, { reload }) };
  const rendered = renderHookWith(
    () => useContentActions(shown.instance, shown.contents, onDownloadStart),
    commands,
  );
  const show = (next: Partial<typeof shown>) => {
    Object.assign(shown, next);
    rendered.rerender();
  };
  return { ...rendered, reload, onDownloadStart, first, show };
}

describe("useContentActions, the switch of a row", () => {
  test("flips back when the switch fails", async () => {
    const switched = deferred<void>();
    const { result, reload } = renderActions({
      content_switch: () =>
        switched.promise.then(() =>
          Promise.reject({ kind: "io", message: "The file is in use." }),
        ),
    });

    act(() => result.current.switchOn(SODIUM, false));
    expect(result.current.switched.get(KEY)).toBe(false);

    await act(async () => switched.resolve());
    await waitFor(() =>
      expect(result.current.failure).toBe("The file is in use."),
    );

    expect(result.current.switched.has(KEY)).toBe(false);
    expect(reload).not.toHaveBeenCalled();
  });

  test("stays flipped until the list was read again", async () => {
    const { result, backend, reload, show } = renderActions({
      content_switch: null,
    });

    act(() => result.current.switchOn(SODIUM, false));
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    await act(async () => undefined);

    expect(result.current.switched.get(KEY)).toBe(false);
    expect(backend.argsOf("content_switch")).toEqual([
      { instance: "pack", path: KEY, enabled: false },
    ]);

    show({ contents: listOf([{ ...SODIUM, enabled: false }]) });

    expect(result.current.switched.has(KEY)).toBe(false);
  });

  test("stays flipped when the list could not be read again", async () => {
    const { result, reload, first, show } = renderActions({
      content_switch: null,
    });
    act(() => result.current.switchOn(SODIUM, false));
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    await act(async () => undefined);

    show({ contents: listOf(first, { stale: true }) });

    expect(result.current.switched.get(KEY)).toBe(false);
  });

  test("keeps the later of two flips of one row", async () => {
    const off = deferred<void>();
    const { result } = renderActions({
      content_switch: ({ enabled }: { enabled?: boolean }) =>
        enabled
          ? null
          : off.promise.then(() =>
              Promise.reject({ kind: "io", message: "The file is in use." }),
            ),
    });

    act(() => result.current.switchOn(SODIUM, false));
    act(() => result.current.switchOn(SODIUM, true));
    await act(async () => off.resolve());
    await waitFor(() =>
      expect(result.current.failure).toBe("The file is in use."),
    );

    expect(result.current.switched.get(KEY)).toBe(true);
  });

  test("forgets what was pending when another instance is opened", async () => {
    const switched = deferred<void>();
    const { result, reload, show } = renderActions({
      content_switch: () => switched.promise,
    });
    act(() => result.current.switchOn(SODIUM, false));

    show({ instance: "other" });
    expect(result.current.switched.size).toBe(0);
    await act(async () => switched.resolve());

    expect(result.current.switched.size).toBe(0);
    expect(reload).not.toHaveBeenCalled();
  });
});

describe("useContentActions, the update of a row", () => {
  test("shows the row as updating until the list was read again", async () => {
    const { result, backend, reload, onDownloadStart, show } = renderActions({
      content_update: { installed: [KEY], skipped: [] },
    });

    act(() => result.current.update(SODIUM, NEWER));
    expect(result.current.updating.has(KEY)).toBe(true);
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    await act(async () => undefined);

    expect(result.current.updating.has(KEY)).toBe(true);
    expect(onDownloadStart).toHaveBeenCalledTimes(1);
    expect(backend.argsOf("content_update")).toEqual([
      { instance: "pack", source: "modrinth", fileId: "8DKvKj0A" },
    ]);

    show({ contents: listOf([SODIUM]) });

    expect(result.current.updating.has(KEY)).toBe(false);
  });

  test("lets the row go when the list could not be read again", async () => {
    const { result, reload, first, show } = renderActions({
      content_update: { installed: [KEY], skipped: [] },
    });
    act(() => result.current.update(SODIUM, NEWER));
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    await act(async () => undefined);

    show({ contents: listOf(first, { stale: true }) });

    expect(result.current.updating.has(KEY)).toBe(false);
  });

  test("explains a file its site refuses to serve", async () => {
    const { result } = renderActions({
      content_update: fails(REFUSED),
      content_plan: MANUAL_PLAN,
    });

    act(() => result.current.update(SODIUM, NEWER));
    await waitFor(() => expect(result.current.manual).toEqual(MANUAL_PLAN));

    expect(result.current.updating.has(KEY)).toBe(false);
    expect(result.current.failure).toBeNull();
  });

  test("reports the refusal when the plan knows a download after all", async () => {
    const { result } = renderActions({
      content_update: fails(REFUSED),
      content_plan: SERVED_PLAN,
    });

    act(() => result.current.update(SODIUM, NEWER));
    await waitFor(() => expect(result.current.failure).toBe(REFUSED.message));

    expect(result.current.manual).toBeNull();
    expect(result.current.updating.has(KEY)).toBe(false);
  });

  test("plans a file known as manual before any download", async () => {
    const { result, backend, onDownloadStart } = renderActions({
      content_plan: MANUAL_PLAN,
    });

    act(() => result.current.update(SODIUM, { ...NEWER, manual: true }));
    await waitFor(() => expect(result.current.manual).toEqual(MANUAL_PLAN));

    expect(backend.argsOf("content_update")).toEqual([]);
    expect(onDownloadStart).not.toHaveBeenCalled();
    expect(result.current.updating.has(KEY)).toBe(false);
  });

  test("downloads a file known as manual once a site serves it", async () => {
    const { result, backend } = renderActions({
      content_plan: SERVED_PLAN,
      content_update: { installed: [KEY], skipped: [] },
    });

    act(() => result.current.update(SODIUM, { ...NEWER, manual: true }));
    await waitFor(() =>
      expect(backend.argsOf("content_update")).toHaveLength(1),
    );

    expect(result.current.manual).toBeNull();
    expect(result.current.updating.has(KEY)).toBe(true);
  });

  test("says nothing about an update the player cancelled", async () => {
    const { result } = renderActions({
      content_update: fails({ kind: "cancelled", message: "Cancelled." }),
    });

    act(() => result.current.update(SODIUM, NEWER));
    await waitFor(() => expect(result.current.updating.has(KEY)).toBe(false));

    expect(result.current.failure).toBeNull();
  });
});

describe("useContentActions, the removal of a row", () => {
  test("removes the row and what the player chose to go with it", async () => {
    const { result, backend, reload } = renderActions({
      content_remove_plan: { neededBy: [], onlyNeeded: ["mods/indium.jar"] },
      content_remove: null,
    });

    act(() => result.current.askDelete(SODIUM));
    await waitFor(() => expect(result.current.deletion).not.toBeNull());
    act(() => result.current.toggleChosen("mods/indium.jar"));
    act(() => result.current.confirmDelete());

    expect(result.current.deletion).toBeNull();
    expect([...result.current.removing.keys()]).toEqual([
      KEY,
      "mods/indium.jar",
    ]);
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    expect(backend.argsOf("content_remove")).toEqual([
      { instance: "pack", paths: [KEY, "mods/indium.jar"] },
    ]);
  });

  test("gives the row back when the removal fails", async () => {
    const { result } = renderActions({
      content_remove_plan: { neededBy: [], onlyNeeded: [] },
      content_remove: fails({ kind: "io", message: "The file is in use." }),
    });
    act(() => result.current.askDelete(SODIUM));
    await waitFor(() => expect(result.current.deletion).not.toBeNull());

    act(() => result.current.confirmDelete());
    await waitFor(() =>
      expect(result.current.failure).toBe("The file is in use."),
    );

    expect(result.current.removing.size).toBe(0);
  });
});

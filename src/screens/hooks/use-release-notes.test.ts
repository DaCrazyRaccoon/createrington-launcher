import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ReleaseNote } from "@/lib/notes";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useReleaseNotes } from "./use-release-notes";

const NEWEST: ReleaseNote = {
  version: "0.5.5",
  date: "2026-11-20",
  summary: "Imports",
  changes: [],
};
const OLDER: ReleaseNote = { ...NEWEST, version: "0.5.4", date: "2026-11-10" };

const UNREADABLE = { kind: "disk", message: "The notes could not be read." };

interface Shown {
  onScreen: boolean;
  wanted: boolean | undefined;
}

function start(commands: Commands, first: Partial<Shown> = {}) {
  const shown: Shown = { onScreen: true, wanted: true, ...first };
  const rendered = renderHookWith(
    () => useReleaseNotes(shown.onScreen, shown.wanted),
    {
      release_notes: { notes: [NEWEST, OLDER], unseen: true },
      release_notes_seen: null,
      ...commands,
    },
  );
  return {
    ...rendered,
    show: (next: Partial<Shown>) => {
      Object.assign(shown, next);
      rendered.rerender();
    },
  };
}

async function loaded(rendered: ReturnType<typeof start>) {
  await waitFor(() => expect(rendered.result.current.notes).toHaveLength(2));
  await act(async () => undefined);
}

describe("useReleaseNotes", () => {
  test("opens notes the player has not seen once the main screen shows, and marks them seen", async () => {
    const { result, backend } = start({});

    await waitFor(() => expect(result.current.open).toBe(true));

    expect(result.current.notes).toEqual([NEWEST, OLDER]);
    expect(result.current.index).toBe(0);
    expect(backend.argsOf("release_notes_seen")).toHaveLength(1);
  });

  test("marks unseen notes as seen without opening them for a player who turned them off", async () => {
    const { result, backend } = start({}, { wanted: false });

    await waitFor(() =>
      expect(backend.argsOf("release_notes_seen")).toHaveLength(1),
    );
    await act(async () => undefined);

    expect(result.current.open).toBe(false);
  });

  test("leaves seen notes closed and unmarked", async () => {
    const rendered = start({
      release_notes: { notes: [NEWEST, OLDER], unseen: false },
    });
    await loaded(rendered);

    expect(rendered.result.current.open).toBe(false);
    expect(rendered.backend.argsOf("release_notes_seen")).toHaveLength(0);
  });

  test("waits for the main screen and for the settings before it decides", async () => {
    const rendered = start({}, { onScreen: false, wanted: undefined });
    await loaded(rendered);

    rendered.show({ onScreen: true });
    await act(async () => undefined);
    expect(rendered.backend.argsOf("release_notes_seen")).toHaveLength(0);

    rendered.show({ onScreen: false, wanted: true });
    await act(async () => undefined);
    expect(rendered.backend.argsOf("release_notes_seen")).toHaveLength(0);
    expect(rendered.result.current.open).toBe(false);

    rendered.show({ onScreen: true });
    await waitFor(() => expect(rendered.result.current.open).toBe(true));
  });

  test("decides once: notes the player closed stay closed", async () => {
    const { result, backend, show } = start({});
    await waitFor(() => expect(result.current.open).toBe(true));

    act(() => result.current.close());
    show({ onScreen: false });
    show({ onScreen: true });
    await act(async () => undefined);

    expect(result.current.open).toBe(false);
    expect(backend.argsOf("release_notes_seen")).toHaveLength(1);
  });

  test("notes the player opened by hand stay open when the decision is not to show them", async () => {
    const rendered = start({}, { wanted: undefined });
    await loaded(rendered);

    act(() => rendered.result.current.show());
    rendered.show({ wanted: false });
    await waitFor(() =>
      expect(rendered.backend.argsOf("release_notes_seen")).toHaveLength(1),
    );
    await act(async () => undefined);

    expect(rendered.result.current.open).toBe(true);
  });

  test("opens on the newest note every time it is shown by hand", async () => {
    const rendered = start({
      release_notes: { notes: [NEWEST, OLDER], unseen: false },
    });
    await loaded(rendered);

    act(() => rendered.result.current.show());
    act(() => rendered.result.current.goTo(1));
    expect(rendered.result.current.index).toBe(1);

    act(() => rendered.result.current.close());
    act(() => rendered.result.current.show());

    expect(rendered.result.current.open).toBe(true);
    expect(rendered.result.current.index).toBe(0);
  });

  test("still opens the notes when they could not be marked as seen", async () => {
    const { result } = start({ release_notes_seen: fails(UNREADABLE) });

    await waitFor(() => expect(result.current.open).toBe(true));
  });

  test("has no notes and stays closed when they cannot be read", async () => {
    const { result, backend } = start({ release_notes: fails(UNREADABLE) });

    await waitFor(() =>
      expect(backend.argsOf("release_notes")).toHaveLength(1),
    );
    await act(async () => undefined);

    expect(result.current.notes).toEqual([]);
    expect(result.current.open).toBe(false);
  });
});

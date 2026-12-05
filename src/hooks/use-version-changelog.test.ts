import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ContentFile } from "@/lib/contents";
import { deferred, fails } from "@/test/backend";
import { SERVED_FILE, TWIN_FILE } from "@/test/content";
import { renderHookWith } from "@/test/render";
import { useVersionChangelog } from "./use-version-changelog";

const OLDER: ContentFile = { ...SERVED_FILE, id: "5000000" };
const SITE_DOWN = { kind: "content-site", message: "CurseForge is down." };

describe("useVersionChangelog", () => {
  test("shows the text a file carries without asking the site", () => {
    const file: ContentFile = { ...SERVED_FILE, changelog: "Fixed a crash." };
    const { result, backend } = renderHookWith(() => useVersionChangelog());

    act(() => result.current.open(file));

    expect(result.current.changelog).toEqual({
      file,
      text: "Fixed a crash.",
      loading: false,
      failure: null,
    });
    expect(backend.argsOf("content_changelog")).toHaveLength(0);
  });

  test("asks CurseForge for the text of a file that carries none", async () => {
    const text = deferred<string | null>();
    const { result, backend } = renderHookWith(() => useVersionChangelog(), {
      content_changelog: () => text.promise,
    });

    act(() => result.current.open(SERVED_FILE));
    expect(result.current.changelog).toEqual({
      file: SERVED_FILE,
      text: null,
      loading: true,
      failure: null,
    });

    await act(async () => text.resolve("Added recipes."));

    expect(result.current.changelog).toMatchObject({
      text: "Added recipes.",
      loading: false,
      failure: null,
    });
    expect(backend.argsOf("content_changelog")).toEqual([
      { source: "curseforge", projectId: "238222", fileId: "5101366" },
    ]);
  });

  test("a Modrinth file without a text has none, and Modrinth is not asked", () => {
    const { result, backend } = renderHookWith(() => useVersionChangelog());

    act(() => result.current.open(TWIN_FILE));

    expect(result.current.changelog).toMatchObject({
      text: null,
      loading: false,
    });
    expect(backend.argsOf("content_changelog")).toHaveLength(0);
  });

  test("says in the site's words why the text could not be read, and in its own otherwise", async () => {
    const { result, backend } = renderHookWith(() => useVersionChangelog(), {
      content_changelog: fails(SITE_DOWN),
    });

    act(() => result.current.open(SERVED_FILE));
    await waitFor(() =>
      expect(result.current.changelog).toMatchObject({
        loading: false,
        failure: "CurseForge is down.",
      }),
    );

    backend.answer("content_changelog", () =>
      Promise.reject(new Error("no answer")),
    );
    act(() => result.current.open(OLDER));
    await waitFor(() =>
      expect(result.current.changelog).toMatchObject({
        file: OLDER,
        loading: false,
        failure: "Could not load the changelog.",
      }),
    );
  });

  test("an answer for a file that is no longer shown is dropped", async () => {
    const first = deferred<string | null>();
    const { result, backend } = renderHookWith(() => useVersionChangelog(), {
      content_changelog: () => first.promise,
    });
    act(() => result.current.open(SERVED_FILE));

    backend.answer("content_changelog", "Older notes.");
    act(() => result.current.open(OLDER));
    await waitFor(() =>
      expect(result.current.changelog?.text).toBe("Older notes."),
    );

    await act(async () => first.resolve("Newer notes."));
    expect(result.current.changelog).toMatchObject({
      file: OLDER,
      text: "Older notes.",
    });
  });

  test("an answer after closing opens nothing", async () => {
    const text = deferred<string | null>();
    const { result } = renderHookWith(() => useVersionChangelog(), {
      content_changelog: () => text.promise,
    });
    act(() => result.current.open(SERVED_FILE));

    act(() => result.current.close());
    await act(async () => text.resolve("Added recipes."));

    expect(result.current.changelog).toBeNull();
  });
});

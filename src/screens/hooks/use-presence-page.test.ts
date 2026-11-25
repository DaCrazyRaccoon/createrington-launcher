import { waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Page } from "@/lib/generated/Page";
import type { Instance } from "@/lib/instances";
import { fails } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { usePresencePage } from "./use-presence-page";

const FIRST: Instance = {
  id: "first",
  name: "First",
  origin: { source: "modrinth", projectId: "abc", versionId: "def" },
  createdAt: 1_792_764_922,
  project: null,
};

function start(page: Page, inLibrary: boolean, commands = {}) {
  const shown = { instance: FIRST, page, inLibrary };
  const rendered = renderHookWith(
    () => usePresencePage(shown.instance, shown.page, shown.inLibrary),
    { presence_page: null, presence_leave: null, ...commands },
  );
  return {
    ...rendered,
    show: (next: Partial<typeof shown>) => {
      Object.assign(shown, next);
      rendered.rerender();
    },
  };
}

describe("usePresencePage", () => {
  test("reports the page with its instance, and without one from the Library", async () => {
    const { backend, show } = start("contents", false);
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toEqual([
        { instance: "first", page: "contents" },
      ]),
    );

    show({ page: "servers", inLibrary: true });

    await waitFor(() =>
      expect(backend.argsOf("presence_page")[1]).toEqual({
        instance: null,
        page: "servers",
      }),
    );
  });

  test("reports again when the instance gets the name or the icon of its project", async () => {
    const { backend, show } = start("overview", false);
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toHaveLength(1),
    );

    show({ instance: { ...FIRST } });
    expect(backend.argsOf("presence_page")).toHaveLength(1);

    show({ instance: { ...FIRST, name: "Fabulously Optimized" } });
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toHaveLength(2),
    );

    show({
      instance: {
        ...FIRST,
        name: "Fabulously Optimized",
        project: {
          name: "Fabulously Optimized",
          summary: null,
          iconUrl: "https://cdn.modrinth.com/fo.png",
          url: "https://modrinth.com/modpack/fabulously-optimized",
        },
      },
    });
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toHaveLength(3),
    );
  });

  test("reports that no page is shown when the main screen goes", async () => {
    const { backend, unmount } = start("overview", false);
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toHaveLength(1),
    );
    expect(backend.argsOf("presence_leave")).toHaveLength(0);

    unmount();

    await waitFor(() =>
      expect(backend.argsOf("presence_leave")).toHaveLength(1),
    );
  });

  test("a report the launcher refuses is left at that", async () => {
    const { backend, show } = start("overview", false, {
      presence_page: fails({ kind: "unknown-instance", message: "Gone" }),
    });
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toHaveLength(1),
    );

    show({ page: "saves" });

    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toHaveLength(2),
    );
  });
});

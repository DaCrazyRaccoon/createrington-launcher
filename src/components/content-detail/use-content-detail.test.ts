import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import {
  detailsOfInstance,
  type ContentFile,
  type ContentVersions,
} from "@/lib/contents";
import { renderHookWith } from "@/test/render";
import { useContentDetail } from "./use-content-detail";

function file(id: string): ContentFile {
  return {
    source: "modrinth",
    projectId: "sodium",
    id,
    fileName: `${id}.jar`,
    size: 1,
    sha1: "0".repeat(40),
    pageUrl: "https://modrinth.com/mod/sodium",
    download: { servedBy: "modrinth", url: "https://cdn.modrinth.com/a.jar" },
    displayName: id,
    version: id,
    releaseType: "release",
    publishedAt: null,
    gameVersions: ["1.21.1"],
    loaders: ["neoforge"],
    dependencies: [],
    downloads: null,
    changelog: null,
  };
}

function page(
  ids: string[],
  newest: string | null,
  installed: string | null,
): ContentVersions {
  return {
    files: ids.map(file),
    pagination: { page: 0, limit: 2, total: 4, totalPages: 2 },
    target: { minecraftVersion: "1.21.1", loader: "neoforge" },
    installed,
    newest: newest === null ? null : file(newest),
  };
}

const ASKED = detailsOfInstance("first");

function start(versions: (args: { page: number }) => ContentVersions) {
  const given = { refreshKey: 0 };
  const rendered = renderHookWith(
    () => useContentDetail(ASKED, "modrinth", "sodium", given.refreshKey),
    {
      content_details: { id: "sodium" },
      content_versions: (args: unknown) => versions(args as { page: number }),
    },
  );
  return {
    ...rendered,
    refresh() {
      given.refreshKey += 1;
      rendered.rerender();
    },
  };
}

describe("useContentDetail", () => {
  test("the file Install means is the one the answer names", async () => {
    const { result, backend } = start(() => page(["v4", "v3"], "v3", null));

    await waitFor(() => expect(result.current.versions).not.toBeNull());

    expect(result.current.newest?.id).toBe("v3");
    expect(result.current.installed).toBeNull();
    expect(backend.argsOf("content_versions")).toEqual([
      { instance: "first", source: "modrinth", projectId: "sodium", page: 0 },
    ]);
  });

  test("no file is named when the site lists none that fits", async () => {
    const { result } = start(() => page([], null, null));

    await waitFor(() => expect(result.current.versionsLoading).toBe(false));

    expect(result.current.newest).toBeNull();
  });

  test("a failure without words of its own names what did not load", async () => {
    const { result } = renderHookWith(
      () => useContentDetail(ASKED, "modrinth", "sodium", 0),
      {
        content_details: () => Promise.reject("broken"),
        content_versions: () => Promise.reject("broken"),
      },
    );

    await waitFor(() =>
      expect(result.current.detailsFailure).toBe("Could not load the project."),
    );
    await waitFor(() =>
      expect(result.current.versionsFailure).toBe(
        "Could not load the versions.",
      ),
    );
  });

  test("a later page asked alone after an install still names it", async () => {
    let installed: string | null = null;
    const { result, refresh } = start(({ page: asked }) =>
      asked === 0
        ? page(["v4", "v3"], "v4", installed)
        : page(["v2", "v1"], "v4", installed),
    );
    await waitFor(() => expect(result.current.versions).not.toBeNull());
    act(() => result.current.goTo(1));
    await waitFor(() =>
      expect(result.current.versions?.files[0].id).toBe("v2"),
    );

    installed = "v4";
    refresh();
    await waitFor(() => expect(result.current.installed).toBe("v4"));

    expect(result.current.page).toBe(1);
    expect(result.current.newest?.id).toBe("v4");
  });
});

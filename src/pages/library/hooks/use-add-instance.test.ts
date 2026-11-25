import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { NO_NARROWING, type ContentCategory } from "@/lib/contents";
import type { Instance } from "@/lib/instances";
import type { PackHit, PackHits } from "@/lib/modpacks";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { FILTERS_OFFERED, SERVED_FILE } from "@/test/content";
import { renderHookWith } from "@/test/render";
import { useAddInstance, type PackSite } from "./use-add-instance";

const NO_HITS: PackHits = {
  projects: [],
  pagination: { page: 1, limit: 20, total: 0, totalPages: 0 },
  sort: "relevance",
};

const CATEGORIES: Record<string, ContentCategory[]> = {
  curseforge: [{ id: "4471", name: "Sci-Fi", parentId: null }],
  modrinth: [{ id: "technology", name: "Technology", parentId: null }],
};

const CHOSEN = { ...NO_NARROWING, categories: ["4471"], loader: "neoforge" };

function created(): Promise<void> {
  return Promise.resolve();
}

function start(firstSite: PackSite) {
  return renderHookWith(() => useAddInstance(created, firstSite, null), {
    pack_search: NO_HITS,
    minecraft_versions: ["1.21.1"],
    content_categories: ({ source }: Args) => CATEGORIES[String(source)],
    content_filters: FILTERS_OFFERED,
  });
}

function sitesAsked(calls: Args[]): unknown[] {
  return calls.map((call) => call.source);
}

describe("useAddInstance", () => {
  test("lists the categories of the site that is open", async () => {
    const { result, backend } = start("curseforge");
    await waitFor(() =>
      expect(result.current.categoryList).toEqual(CATEGORIES.curseforge),
    );

    act(() => result.current.setPackSite("modrinth"));

    expect(result.current.categoryList).toBeNull();
    await waitFor(() =>
      expect(result.current.categoryList).toEqual(CATEGORIES.modrinth),
    );

    act(() => result.current.setPackSite("curseforge"));

    expect(result.current.categoryList).toEqual(CATEGORIES.curseforge);
    expect(sitesAsked(backend.argsOf("content_categories"))).toEqual([
      "curseforge",
      "modrinth",
    ]);
  });

  test("drops the chosen filters when the site changes", async () => {
    const { result, backend } = start("curseforge");
    act(() => result.current.narrow(CHOSEN));
    expect(result.current.filterCount).toBe(2);

    act(() => result.current.setPackSite("modrinth"));

    expect(result.current.narrowing).toEqual(NO_NARROWING);
    expect(result.current.filterCount).toBe(0);
    await waitFor(() =>
      expect(sitesAsked(backend.argsOf("pack_search"))).toContain("modrinth"),
    );
    const onModrinth = backend
      .argsOf("pack_search")
      .filter((call) => call.source === "modrinth");
    expect(onModrinth).toHaveLength(1);
    expect(onModrinth[0].filters).toMatchObject({
      categories: [],
      loader: null,
    });
  });

  test("keeps the filters while the Createrington modpacks are shown", async () => {
    const { result } = start("modrinth");
    const chosen = { ...NO_NARROWING, minecraftVersion: "1.21.1" };
    act(() => result.current.narrow(chosen));

    act(() => result.current.setPackSite("createrington"));
    act(() => result.current.setPackSite("modrinth"));

    expect(result.current.narrowing).toEqual(chosen);
    await waitFor(() => expect(result.current.loading).toBe(false));
  });

  test("offers the categories again after they failed to load", async () => {
    const { result, backend } = start("curseforge");
    backend.answer("content_categories", () =>
      Promise.reject({ kind: "network", message: "Offline." }),
    );
    act(() => result.current.setPackSite("modrinth"));
    await waitFor(() => expect(result.current.categoriesFailed).toBe(true));

    backend.answer("content_categories", CATEGORIES.modrinth);
    act(() => result.current.retryCategories());

    await waitFor(() =>
      expect(result.current.categoryList).toEqual(CATEGORIES.modrinth),
    );
    expect(result.current.categoriesFailed).toBe(false);
  });

  test("names the sort each site's answer came in", async () => {
    const { result, backend } = start("curseforge");
    backend.answer("pack_search", ({ source }: Args) => ({
      ...NO_HITS,
      sort: source === "modrinth" ? "downloads" : "relevance",
    }));
    await waitFor(() => expect(result.current.sort).toBe("relevance"));

    act(() => result.current.setPackSite("modrinth"));

    await waitFor(() => expect(result.current.sort).toBe("downloads"));
  });
});

const COGS: PackHit = {
  instance: null,
  downloads: 1200,
  source: "modrinth",
  id: "cogs",
  slug: "cogs-and-steam",
  kind: "modpack",
  name: "Cogs & Steam",
  summary: null,
  author: null,
  iconUrl: null,
  url: "https://modrinth.com/modpack/cogs-and-steam",
};

const ADDED: Instance = {
  id: "cogs-and-steam",
  name: "Cogs & Steam",
  origin: { source: "modrinth", projectId: "cogs", versionId: "v9" },
  createdAt: 0,
  project: null,
};

const NEWEST = { ...SERVED_FILE, source: "modrinth", id: "v9" };

function startInstalling(commands: Commands) {
  const onCreated = vi.fn(() => Promise.resolve());
  const hook = renderHookWith(
    () => useAddInstance(onCreated, "modrinth", null),
    {
      pack_search: NO_HITS,
      minecraft_versions: ["1.21.1"],
      content_categories: [],
      content_filters: FILTERS_OFFERED,
      pack_newest: NEWEST,
      ...commands,
    },
  );
  return { ...hook, onCreated };
}

describe("useAddInstance, installing", () => {
  test("adds the newest version that fits the chosen loader and Minecraft version, and hands the instance on", async () => {
    const added = deferred<Instance>();
    const { result, backend, onCreated } = startInstalling({
      instance_add_pack_version: () => added.promise,
    });
    act(() =>
      result.current.narrow({
        ...NO_NARROWING,
        loader: "neoforge",
        minecraftVersion: "1.21.1",
      }),
    );

    act(() => result.current.install(COGS));
    expect(result.current.installing).toBe("modrinth:cogs");
    await waitFor(() =>
      expect(backend.argsOf("instance_add_pack_version")).toEqual([
        { source: "modrinth", versionId: "v9" },
      ]),
    );
    await act(async () => added.resolve(ADDED));

    expect(result.current.installing).toBeNull();
    expect(result.current.installFailure).toBeNull();
    expect(onCreated).toHaveBeenCalledWith(ADDED);
    expect(backend.argsOf("pack_newest")).toEqual([
      {
        source: "modrinth",
        projectId: "cogs",
        loader: "neoforge",
        minecraftVersion: "1.21.1",
      },
    ]);
  });

  test("adds a version picked in the detail without asking for the newest", async () => {
    const { result, backend, onCreated } = startInstalling({
      instance_add_pack_version: ADDED,
    });

    act(() => result.current.installFile(COGS, { ...SERVED_FILE, id: "v7" }));

    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(ADDED));
    expect(backend.argsOf("pack_newest")).toEqual([]);
    expect(backend.argsOf("instance_add_pack_version")).toEqual([
      { source: "modrinth", versionId: "v7" },
    ]);
  });

  test("names the modpack that could not be added and why, until it is dismissed", async () => {
    const { result, onCreated } = startInstalling({
      pack_newest: fails({
        kind: "content-site",
        message: "Modrinth lists no version for this game.",
      }),
    });

    act(() => result.current.install(COGS));

    await waitFor(() =>
      expect(result.current.installFailure).toEqual({
        key: "modrinth:cogs",
        message: "Modrinth lists no version for this game.",
      }),
    );
    expect(result.current.installing).toBeNull();
    expect(onCreated).not.toHaveBeenCalled();

    act(() => result.current.dismissFailure());
    expect(result.current.installFailure).toBeNull();
  });

  test("says nothing when the player cancelled the install", async () => {
    const { result, backend } = startInstalling({
      instance_add_pack_version: fails({
        kind: "cancelled",
        message: "The install was cancelled.",
      }),
    });

    act(() => result.current.install(COGS));

    await waitFor(() =>
      expect(backend.argsOf("instance_add_pack_version")).toHaveLength(1),
    );
    await waitFor(() => expect(result.current.installing).toBeNull());
    expect(result.current.installFailure).toBeNull();
  });
});

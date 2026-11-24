import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { NO_NARROWING, type ContentCategory } from "@/lib/contents";
import type { PackHits } from "@/lib/modpacks";
import type { Args } from "@/test/backend";
import { FILTERS_OFFERED } from "@/test/content";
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

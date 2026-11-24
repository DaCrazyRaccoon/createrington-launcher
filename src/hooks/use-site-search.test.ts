import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import {
  NO_NARROWING,
  searchOfInstance,
  type ContentHits,
  type ContentSite,
} from "@/lib/contents";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { FILTERS_OFFERED } from "@/test/content";
import { renderHookWith } from "@/test/render";
import { useSiteSearch } from "./use-site-search";

const SOURCE = searchOfInstance("staging");
const PAGES = 3;
const CHOSEN = { ...NO_NARROWING, categories: ["technology"] };

function hitsOf(name: string): ContentHits {
  return {
    projects: [
      {
        installed: null,
        downloads: 1200,
        source: "modrinth",
        id: name,
        slug: name,
        kind: "mod",
        name,
        summary: null,
        author: null,
        iconUrl: null,
        url: `https://modrinth.com/mod/${name}`,
      },
    ],
    pagination: { page: 0, limit: 20, total: 60, totalPages: PAGES },
    target: { minecraftVersion: "1.21.1", loader: "neoforge" },
    sort: "relevance",
  };
}

function pageOf({ source, page }: Args): ContentHits {
  return hitsOf(`${String(source)} ${String(page)}`);
}

function start(
  commands: Commands = {},
  blockedSite: ContentSite | null = null,
  paused = false,
) {
  return renderHookWith(
    () =>
      useSiteSearch(SOURCE, {
        firstSite: "curseforge",
        firstKind: "mod",
        blockedSite,
        paused,
      }),
    {
      content_search: pageOf,
      content_categories: [],
      content_filters: FILTERS_OFFERED,
      ...commands,
    },
  );
}

function shownOf(hits: ContentHits | null): string | null {
  return hits?.projects[0].name ?? null;
}

function asked(calls: Args[]): string[] {
  return calls.map((call) => `${String(call.source)} ${String(call.page)}`);
}

describe("useSiteSearch", () => {
  test("names the sort the site says before an answer, then the answer's, and a picked one at once", async () => {
    const first = deferred<ContentHits>();
    const typed = deferred<ContentHits>();
    const { result, backend } = start({
      content_search: ({ text, filters }: Args) =>
        (filters as { sort: string | null }).sort !== null
          ? pageOf({ source: "sorted", page: 0 })
          : text === ""
            ? first.promise
            : typed.promise,
    });
    expect(result.current.sort).toBeNull();
    await waitFor(() => expect(result.current.sort).toBe("downloads"));

    await act(async () => {
      first.resolve({ ...hitsOf("curseforge 0"), sort: "updated" });
      await first.promise;
    });
    await waitFor(() => expect(result.current.sort).toBe("updated"));

    act(() => result.current.setText("sodium"));
    act(() => result.current.submit());
    expect(shownOf(result.current.results)).toBe("curseforge 0");
    expect(result.current.sort).toBe("relevance");
    await act(async () => {
      typed.resolve({ ...hitsOf("typed 0"), sort: "newest" });
      await typed.promise;
    });
    await waitFor(() => expect(result.current.sort).toBe("newest"));
    expect(shownOf(result.current.results)).toBe("typed 0");

    act(() => result.current.setSort("updated"));
    expect(result.current.sort).toBe("updated");
    await waitFor(() => expect(result.current.loading).toBe(false));
    const calls = backend.argsOf("content_search");
    expect(calls[calls.length - 1].filters).toMatchObject({ sort: "updated" });
  });

  test("asks the other site from its first page and drops the filters", async () => {
    const { result, backend } = start();
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 0"),
    );
    act(() => result.current.narrow(CHOSEN));
    act(() => result.current.goTo(1));
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 1"),
    );

    act(() => result.current.setSite("modrinth"));

    expect(result.current.site).toBe("modrinth");
    expect(result.current.page).toBe(0);
    expect(result.current.results).toBeNull();
    expect(result.current.loading).toBe(true);
    expect(result.current.narrowing).toEqual(NO_NARROWING);
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("modrinth 0"),
    );
    const onModrinth = backend
      .argsOf("content_search")
      .filter((call) => call.source === "modrinth");
    expect(onModrinth).toHaveLength(1);
    expect(onModrinth[0]).toMatchObject({
      instance: "staging",
      kind: "mod",
      filters: { categories: [] },
    });
  });

  test("answers a page it already asked for without asking again", async () => {
    const { result, backend } = start();
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 0"),
    );
    const first = result.current.resultsKey;

    act(() => result.current.goTo(1));

    expect(shownOf(result.current.results)).toBe("curseforge 0");
    expect(result.current.resultsKey).toBe(first);
    expect(result.current.loading).toBe(true);
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 1"),
    );
    expect(result.current.resultsKey).not.toBe(first);

    act(() => result.current.goTo(0));

    expect(shownOf(result.current.results)).toBe("curseforge 0");
    expect(result.current.loading).toBe(false);
    expect(asked(backend.argsOf("content_search"))).toEqual([
      "curseforge 0",
      "curseforge 1",
    ]);
  });

  test("never goes before the first page", async () => {
    const { result } = start();

    act(() => result.current.goTo(-1));

    expect(result.current.page).toBe(0);
    await waitFor(() => expect(result.current.loading).toBe(false));
  });

  test("says why a search failed and asks again once that is dismissed", async () => {
    const { result, backend } = start({
      content_search: fails({ kind: "network", message: "Offline." }),
    });
    await waitFor(() => expect(result.current.failure).toBe("Offline."));
    expect(result.current.loading).toBe(false);
    expect(result.current.results).toBeNull();
    expect(backend.argsOf("content_search")).toHaveLength(1);

    backend.answer("content_search", pageOf);
    act(() => result.current.dismissFailure());

    expect(result.current.failure).toBeNull();
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 0"),
    );
  });

  test("keeps a failed page apart from the pages that answered", async () => {
    const { result, backend } = start();
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 0"),
    );
    backend.answer(
      "content_search",
      fails({ kind: "network", message: "Offline." }),
    );

    act(() => result.current.goTo(1));

    await waitFor(() => expect(result.current.failure).toBe("Offline."));

    act(() => result.current.goTo(0));

    expect(result.current.failure).toBeNull();
    expect(shownOf(result.current.results)).toBe("curseforge 0");
  });

  test("asks for the shown page again on a refresh and forgets the others", async () => {
    const { result, backend } = start();
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 0"),
    );
    act(() => result.current.goTo(1));
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 1"),
    );
    const again = deferred<ContentHits>();
    backend.answer("content_search", () => again.promise);

    act(() => result.current.refresh());

    expect(shownOf(result.current.results)).toBe("curseforge 1");
    expect(result.current.loading).toBe(false);
    await waitFor(() =>
      expect(asked(backend.argsOf("content_search"))).toEqual([
        "curseforge 0",
        "curseforge 1",
        "curseforge 1",
      ]),
    );

    await act(async () => {
      again.resolve(hitsOf("fresh"));
      await again.promise;
    });

    expect(shownOf(result.current.results)).toBe("fresh");
    backend.answer("content_search", pageOf);

    act(() => result.current.goTo(0));

    expect(result.current.loading).toBe(true);
    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("curseforge 0"),
    );
    expect(backend.argsOf("content_search")).toHaveLength(4);
  });

  test("asks a blocked site for nothing", async () => {
    const { result, backend } = start({}, "curseforge");
    expect(result.current.loading).toBe(false);

    act(() => result.current.setSite("modrinth"));

    await waitFor(() =>
      expect(shownOf(result.current.results)).toBe("modrinth 0"),
    );
    expect(asked(backend.argsOf("content_search"))).toEqual(["modrinth 0"]);
    expect(
      backend.argsOf("content_categories").map((call) => call.source),
    ).toEqual(["modrinth"]);
  });

  test("searches nothing while it is paused", async () => {
    const { result, backend } = start({}, null, true);
    await waitFor(() => expect(result.current.categoryList).toEqual([]));

    expect(result.current.loading).toBe(false);
    expect(backend.argsOf("content_search")).toHaveLength(0);
  });

  test("counts the results of filters that are not applied yet", async () => {
    const { result, backend } = start({ content_count: 42 });

    await expect(result.current.countWith(CHOSEN)).resolves.toBe(42);

    expect(backend.argsOf("content_count")[0]).toMatchObject({
      instance: "staging",
      source: "curseforge",
      kind: "mod",
      filters: { categories: ["technology"] },
    });
    expect(result.current.filterCount).toBe(0);
    await waitFor(() => expect(result.current.loading).toBe(false));
  });
});

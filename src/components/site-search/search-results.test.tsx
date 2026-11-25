import type { ComponentProps } from "react";
import { screen } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { renderWith } from "@/test/render";
import { SearchResults } from "./search-results";

interface Hit {
  id: string;
  name: string;
}

type Search = ComponentProps<typeof SearchResults<Hit>>["search"];

const FOUND: Hit[] = [
  { id: "sodium", name: "Sodium" },
  { id: "jade", name: "Jade" },
];

function searchWith(change: Partial<Search> = {}): Search {
  return {
    results: { projects: FOUND },
    resultsKey: "mod:sodium:0",
    loading: false,
    failure: null,
    dismissFailure: () => undefined,
    ...change,
  };
}

function results(
  search: Search,
  unavailable = false,
  onOpenSettings = vi.fn(),
) {
  return (
    <SearchResults
      search={search}
      loadingRows={3}
      unavailable={unavailable}
      onOpenSettings={onOpenSettings}
    >
      {(hit: Hit) => <p key={hit.id}>{hit.name}</p>}
    </SearchResults>
  );
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("SearchResults", () => {
  test("draws a row for each project found", () => {
    renderWith(results(searchWith()));

    expect(screen.getByText("Sodium")).toBeTruthy();
    expect(screen.getByText("Jade")).toBeTruthy();
    expect(screen.queryByText("Nothing matches.")).toBeNull();
  });

  test("holds the place of the rows until the first answer", () => {
    const { container } = renderWith(results(searchWith({ results: null })));

    expect(container.querySelector("[aria-busy='true']")).not.toBeNull();
    expect(screen.queryByText("Sodium")).toBeNull();
    expect(screen.queryByText("Nothing matches.")).toBeNull();
  });

  test("says so when nothing matches", () => {
    renderWith(results(searchWith({ results: { projects: [] } })));

    expect(screen.getByText("Nothing matches.")).toBeTruthy();
  });

  test("shows a failure in place of the rows until it is dismissed", async () => {
    const dismissFailure = vi.fn();
    const { user } = renderWith(
      results(
        searchWith({ failure: "Modrinth did not answer.", dismissFailure }),
      ),
    );

    expect(screen.getByRole("alert").textContent).toBe(
      "Modrinth did not answer.",
    );
    expect(screen.queryByText("Sodium")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(dismissFailure).toHaveBeenCalledOnce();
  });

  test("sends the player to Settings while the site is not available, whatever was found", async () => {
    const onOpenSettings = vi.fn();
    const { user } = renderWith(
      results(
        searchWith({ failure: "Modrinth did not answer." }),
        true,
        onOpenSettings,
      ),
    );

    expect(screen.getByRole("alert").textContent).toContain(
      "CurseForge is not available",
    );
    expect(screen.queryByText("Modrinth did not answer.")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Open Settings" }));

    expect(onOpenSettings).toHaveBeenCalledOnce();
  });

  test("goes back to the top when another search is on screen, not on a new render of the same one", () => {
    const scrolled = vi.spyOn(Element.prototype, "scrollTo");
    const { rerender } = renderWith(results(searchWith()));
    expect(scrolled).toHaveBeenCalledTimes(1);

    rerender(results(searchWith({ loading: true })));
    expect(scrolled).toHaveBeenCalledTimes(1);

    rerender(results(searchWith({ resultsKey: "mod:sodium:1" })));
    expect(scrolled).toHaveBeenCalledTimes(2);
    expect(scrolled).toHaveBeenLastCalledWith({ top: 0 });
  });
});

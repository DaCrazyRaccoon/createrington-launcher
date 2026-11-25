import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Narrowable } from "@/hooks/use-site-search";
import { NO_NARROWING } from "@/lib/contents";
import { FILTERS_OFFERED } from "@/test/content";
import { renderWith } from "@/test/render";
import { FiltersButton, SortMenu } from "./search-filters";

function searchWith(change: Partial<Narrowable> = {}): Narrowable {
  return {
    kind: "mod",
    site: "modrinth",
    sort: "downloads",
    categoryList: [],
    categoriesFailed: false,
    offered: FILTERS_OFFERED,
    narrowing: NO_NARROWING,
    filterCount: 0,
    target: null,
    minecraftVersions: null,
    setSort: () => undefined,
    narrow: () => undefined,
    countWith: () => Promise.resolve(12),
    retryCategories: () => undefined,
    ...change,
  };
}

describe("SortMenu", () => {
  test("names the order the results are in", () => {
    renderWith(<SortMenu search={searchWith()} />);

    expect(
      screen.getByRole("button", { name: "Sort by Downloads" }).textContent,
    ).toBe("Downloads");
  });

  test("stays a plain Sort button while no order is known", () => {
    renderWith(<SortMenu search={searchWith({ sort: null })} />);

    expect(screen.getByRole("button", { name: "Sort" }).textContent).toBe("");
  });

  test("offers the four orders with the current one ticked and picks another", async () => {
    const setSort = vi.fn();
    const { user } = renderWith(<SortMenu search={searchWith({ setSort })} />);

    await user.click(screen.getByRole("button", { name: "Sort by Downloads" }));

    const orders = screen.getAllByRole("menuitemcheckbox");
    expect(orders.map((order) => order.textContent)).toEqual([
      "Relevance",
      "Downloads",
      "Newest",
      "Updated",
    ]);
    expect(orders.map((order) => order.getAttribute("aria-checked"))).toEqual([
      "false",
      "true",
      "false",
      "false",
    ]);

    await user.click(screen.getByRole("menuitemcheckbox", { name: "Newest" }));

    expect(setSort).toHaveBeenCalledExactlyOnceWith("newest");
  });
});

describe("FiltersButton", () => {
  test("says how many filters are active", () => {
    renderWith(<FiltersButton search={searchWith({ filterCount: 3 })} />);

    expect(
      screen.getByRole("button", { name: "Filters, 3 active" }),
    ).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("opens the filters without asking for the categories again when they are known", async () => {
    const retryCategories = vi.fn();
    const { user } = renderWith(
      <FiltersButton search={searchWith({ retryCategories })} />,
    );

    await user.click(screen.getByRole("button", { name: "Filters, 0 active" }));

    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(retryCategories).not.toHaveBeenCalled();
  });

  test("asks for the categories again on opening when they could not be read", async () => {
    const retryCategories = vi.fn();
    const { user } = renderWith(
      <FiltersButton
        search={searchWith({ categoriesFailed: true, retryCategories })}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Filters, 0 active" }));

    expect(retryCategories).toHaveBeenCalledOnce();
    expect(screen.getByRole("dialog")).toBeTruthy();
  });
});

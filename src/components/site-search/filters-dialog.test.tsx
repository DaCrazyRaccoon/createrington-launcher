import { screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Narrowable } from "@/hooks/use-site-search";
import {
  NO_NARROWING,
  type ContentCategory,
  type FiltersOffered,
} from "@/lib/contents";
import { FILTERS_OFFERED } from "@/test/content";
import { renderWith } from "@/test/render";
import { FiltersDialog } from "./filters-dialog";

const CATEGORIES: ContentCategory[] = [
  { id: "storage", name: "Storage", parentId: null },
  { id: "technology", name: "Technology", parentId: null },
  { id: "utility", name: "Utility", parentId: null },
];

function renderDialog(offered: FiltersOffered | null, total = 12) {
  const search: Narrowable = {
    kind: "mod",
    site: "curseforge",
    sort: "relevance",
    categoryList: CATEGORIES,
    categoriesFailed: false,
    offered,
    narrowing: NO_NARROWING,
    filterCount: 0,
    target: null,
    minecraftVersions: null,
    setSort: () => undefined,
    narrow: () => undefined,
    countWith: () => Promise.resolve(total),
    retryCategories: () => undefined,
  };
  return renderWith(
    <FiltersDialog search={search} open onClose={() => undefined} />,
  );
}

describe("FiltersDialog", () => {
  test("shows the filters the site offers for the kind", () => {
    renderDialog(FILTERS_OFFERED);

    expect(screen.getByText("Environment")).toBeTruthy();
    expect(screen.getByText("Updated within")).toBeTruthy();
    expect(screen.getByText("License")).toBeTruthy();
    expect(screen.getByText("Open source only")).toBeTruthy();
    expect(screen.queryByText("Loader")).toBeNull();
    expect(screen.queryByText("Minecraft version")).toBeNull();
  });

  test("leaves out what the site does not narrow by", () => {
    renderDialog({
      ...FILTERS_OFFERED,
      environment: false,
      updatedWithin: false,
      license: false,
      openSource: false,
      loader: true,
      minecraftVersion: true,
    });

    expect(screen.getByText("Loader")).toBeTruthy();
    expect(screen.getByText("Minecraft version")).toBeTruthy();
    expect(screen.queryByText("Environment")).toBeNull();
    expect(screen.queryByText("License")).toBeNull();
    expect(screen.queryByText("Open source only")).toBeNull();
  });

  test("takes as many categories as the site does", async () => {
    const { user } = renderDialog({ ...FILTERS_OFFERED, mostCategories: 2 });
    expect(screen.getByText("0 of 2 selected")).toBeTruthy();

    await user.click(screen.getByRole("checkbox", { name: "Storage" }));
    await user.click(screen.getByRole("checkbox", { name: "Technology" }));

    expect(screen.getByText("2 of 2 selected")).toBeTruthy();
    const third = screen.getByRole("checkbox", { name: "Utility" });
    expect(third).toHaveProperty("disabled", true);
  });

  test("marks a count that reaches where the site stops counting", async () => {
    renderDialog({ ...FILTERS_OFFERED, mostResults: 10_000 }, 10_000);

    expect(await screen.findByText("(10,000+)")).toBeTruthy();
  });
});

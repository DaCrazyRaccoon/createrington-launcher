import type { ComponentProps } from "react";
import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { SchematicRow } from "@/lib/schematics";
import type { SchematicViewer } from "@/pages/modpack/schematics/components/SchematicViewer";
import type { Schematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import { renderWith } from "@/test/render";
import { sizeEveryElement } from "@/test/sized";
import { SchematicsPage } from "./SchematicsPage";

vi.mock("@/pages/modpack/schematics/components/SchematicViewer", () => ({
  SchematicViewer: (props: ComponentProps<typeof SchematicViewer>) => (
    <div role="dialog" aria-label={props.schematic.name}>
      <p>
        {props.position} of {props.count}
      </p>
      <button type="button" onClick={() => props.onStep(props.position)}>
        Next
      </button>
      <button type="button" onClick={() => void props.onDelete()}>
        Delete
      </button>
      <button type="button" onClick={props.onReveal}>
        Reveal
      </button>
      <button type="button" onClick={() => props.onSaved("copy.nbt")}>
        Save a copy
      </button>
      <button type="button" onClick={props.onClose}>
        Close
      </button>
    </div>
  ),
}));

function schematicNamed(name: string, damaged = false): SchematicRow {
  return {
    thumbnailUrl: damaged ? null : `${name}.png`,
    file: `${name}.nbt`,
    name,
    bytes: 2048,
    modifiedAt: 0,
    size: damaged ? null : [3, 4, 5],
    blocks: damaged ? null : 1200,
    damaged,
  };
}

const HOUSE = schematicNamed("house");
const BROKEN = schematicNamed("broken", true);
const TOWER = schematicNamed("tower");
const LISTED = [HOUSE, BROKEN, TOWER];

function renderPage(more: Partial<Schematics> = {}) {
  const handlers = {
    retry: vi.fn(),
    add: vi.fn(),
    remove: vi.fn(() => Promise.resolve(true)),
    reveal: vi.fn(),
    openFolder: vi.fn(),
    reload: vi.fn(() => Promise.resolve()),
  };
  const page = (rows: SchematicRow[] | null) => (
    <SchematicsPage
      instance="pack"
      schematics={{
        failed: false,
        error: null,
        adding: false,
        ...handlers,
        ...more,
        rows,
      }}
      notice={null}
    />
  );
  const rendered = renderWith(
    page("rows" in more ? (more.rows ?? null) : LISTED),
  );
  return {
    ...rendered,
    ...handlers,
    list: (rows: SchematicRow[]) => rendered.rerender(page(rows)),
  };
}

function tileOf(name: string): HTMLButtonElement {
  return screen.getByRole("button", { name: `Open the schematic ${name}` });
}

sizeEveryElement(1000, 600);

describe("SchematicsPage, the list", () => {
  test("shows each schematic with its size, and one it cannot read as a tile that does not open", () => {
    renderPage();

    expect(
      within(tileOf("house")).getByText("3 x 4 x 5 · 1,200 blocks"),
    ).toBeTruthy();
    expect(
      within(tileOf("broken")).getByText(
        "Not a schematic the launcher can read",
      ),
    ).toBeTruthy();
    expect(tileOf("broken").disabled).toBe(true);
    expect(tileOf("tower").disabled).toBe(false);
  });

  test("holds the place of the tiles while the schematics are being read", () => {
    renderPage({ rows: null });

    expect(
      screen.queryByRole("button", { name: /^Open the schematic / }),
    ).toBeNull();
    expect(screen.queryByText("No schematics yet")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("says in the words Rust gave that the schematics could not be read, and asks again", async () => {
    const { user, retry } = renderPage({
      rows: null,
      failed: true,
      error: { kind: "io", message: "The folder is locked." },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "The folder is locked.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("tells a folder without schematics from a search that matches none", async () => {
    const empty = renderPage({ rows: [] });
    expect(screen.getByText("No schematics yet")).toBeTruthy();
    empty.unmount();

    const { user } = renderPage();
    await user.type(
      screen.getByRole("textbox", { name: "Search the schematics" }),
      "tow",
    );
    expect(
      screen.queryByRole("button", { name: /schematic house/ }),
    ).toBeNull();
    expect(tileOf("tower")).toBeTruthy();

    await user.type(
      screen.getByRole("textbox", { name: "Search the schematics" }),
      "n",
    );
    expect(screen.getByText("No schematic matches the search")).toBeTruthy();
    expect(screen.queryByText("No schematics yet")).toBeNull();
  });

  test("adds a schematic and opens the folder from the header", async () => {
    const { user, add, openFolder } = renderPage();

    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.click(
      screen.getByRole("button", { name: "Open the schematics folder" }),
    );

    expect(add).toHaveBeenCalledTimes(1);
    expect(openFolder).toHaveBeenCalledTimes(1);
  });
});

describe("SchematicsPage, the viewer", () => {
  test("opens the schematic that was clicked and counts only the ones that open", async () => {
    const { user } = renderPage();

    await user.click(tileOf("tower"));

    const viewer = screen.getByRole("dialog", { name: "tower" });
    expect(within(viewer).getByText("2 of 2")).toBeTruthy();

    await user.click(within(viewer).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("steps past a schematic it cannot read", async () => {
    const { user } = renderPage();
    await user.click(tileOf("house"));

    await user.click(screen.getByRole("button", { name: "Next" }));

    expect(screen.getByRole("dialog", { name: "tower" })).toBeTruthy();
  });

  test("deletes and reveals the file of the schematic that is open", async () => {
    const { user, remove, reveal } = renderPage();
    await user.click(tileOf("tower"));

    await user.click(screen.getByRole("button", { name: "Reveal" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));

    expect(reveal).toHaveBeenCalledWith("tower.nbt");
    expect(remove).toHaveBeenCalledWith("tower.nbt");
  });

  test("lists again after a save and moves to the file that was saved", async () => {
    const { user, reload, list } = renderPage();
    await user.click(tileOf("house"));

    await user.click(screen.getByRole("button", { name: "Save a copy" }));
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    list([...LISTED, schematicNamed("copy")]);

    const viewer = await screen.findByRole("dialog", { name: "copy" });
    expect(within(viewer).getByText("3 of 3")).toBeTruthy();
  });
});

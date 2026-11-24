import { fireEvent, screen, within } from "@testing-library/react";
import { Trash2 } from "lucide-react";
import { describe, expect, test, vi } from "vitest";
import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { renderWith } from "@/test/render";

interface Mod {
  id: string;
  name: string;
  version: string | null;
}

const MODS: Mod[] = [
  { id: "sodium", name: "Sodium", version: "0.6.0" },
  { id: "jade", name: "Jade", version: null },
  { id: "create", name: "Create", version: "6.0.4" },
];

const COLUMNS: DataTableColumn<Mod>[] = [
  { key: "name", header: "Name", width: 200, render: (mod) => mod.name },
  {
    key: "version",
    header: "Version",
    width: 100,
    render: (mod) => mod.version,
  },
  {
    key: "note",
    header: "Note",
    width: 160,
    render: (mod) => (
      <>
        <input aria-label={`Note on ${mod.name}`} />
        <span data-row-action>Pick {mod.name}</span>
      </>
    ),
  },
];

interface Setup {
  onRowClick?: (mod: Mod) => void;
  onRemove?: (mod: Mod) => void;
  onMenu?: (mod: Mod) => void;
  loading?: boolean;
}

function renderTable({ onRowClick, onRemove, onMenu, loading }: Setup) {
  return renderWith(
    <DataTable
      columns={COLUMNS}
      rows={MODS}
      rowKey={(mod) => mod.id}
      loading={loading}
      loadingRows={4}
      onRowClick={onRowClick}
      onRowContextMenu={onMenu && ((mod) => onMenu(mod))}
      actions={
        onRemove &&
        ((mod) => [
          {
            label: `Remove ${mod.name}`,
            icon: Trash2,
            hint: false,
            onClick: () => onRemove(mod),
          },
        ])
      }
    />,
  );
}

function rowOf(name: string): HTMLElement {
  const row = screen.getByText(name).closest("tr");
  if (!row) throw new Error(`no row for ${name}`);
  return row;
}

describe("DataTable, a row that opens", () => {
  test("opens with its own row on a click on a cell", async () => {
    const onRowClick = vi.fn();
    const { user } = renderTable({ onRowClick });

    await user.click(screen.getByText("Jade"));

    expect(onRowClick).toHaveBeenCalledExactlyOnceWith(MODS[1]);
  });

  test("stays closed on a click on a control, a marked element or an action inside it", async () => {
    const onRowClick = vi.fn();
    const onRemove = vi.fn();
    const { user } = renderTable({ onRowClick, onRemove });

    await user.click(screen.getByRole("textbox", { name: "Note on Sodium" }));
    await user.click(screen.getByText("Pick Sodium"));
    await user.click(screen.getByRole("button", { name: "Remove Sodium" }));

    expect(onRowClick).not.toHaveBeenCalled();
    expect(onRemove).toHaveBeenCalledExactlyOnceWith(MODS[0]);
  });

  test("opens on Enter and Space while the row has the focus, not while a field inside it has", async () => {
    const onRowClick = vi.fn();
    const { user } = renderTable({ onRowClick });

    rowOf("Create").focus();
    await user.keyboard("{Enter}");
    await user.keyboard(" ");
    expect(onRowClick).toHaveBeenCalledTimes(2);
    expect(onRowClick).toHaveBeenLastCalledWith(MODS[2]);

    await user.type(
      screen.getByRole("textbox", { name: "Note on Create" }),
      "a b{Enter}",
    );
    expect(onRowClick).toHaveBeenCalledTimes(2);
  });

  test("hands the focus to the next and the previous row on the arrow keys and stops at the ends", async () => {
    const { user } = renderTable({ onRowClick: () => undefined });

    rowOf("Sodium").focus();
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(rowOf("Jade"));
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(document.activeElement).toBe(rowOf("Create"));
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowUp}");
    expect(document.activeElement).toBe(rowOf("Sodium"));
  });

  test("leaves the arrow keys to a field inside the row", async () => {
    const { user } = renderTable({ onRowClick: () => undefined });
    const note = screen.getByRole("textbox", { name: "Note on Sodium" });

    note.focus();
    await user.keyboard("{ArrowDown}");

    expect(document.activeElement).toBe(note);
  });
});

describe("DataTable, its rows", () => {
  test("cannot be focused or opened when the table opens nothing", async () => {
    const { user } = renderTable({});

    await user.tab();

    expect(document.activeElement).toBe(
      screen.getByRole("textbox", { name: "Note on Sodium" }),
    );
    expect(rowOf("Sodium").hasAttribute("tabindex")).toBe(false);
  });

  test("show a dash where a cell has nothing to say", () => {
    renderTable({});

    const cells = within(rowOf("Jade")).getAllByRole("cell");
    expect(cells[1].textContent).toBe("-");
    expect(within(rowOf("Sodium")).getAllByRole("cell")[1].textContent).toBe(
      "0.6.0",
    );
  });

  test("hand the row to the context menu handler", () => {
    const onMenu = vi.fn();
    renderTable({ onMenu });

    fireEvent.contextMenu(screen.getByText("Create"));

    expect(onMenu).toHaveBeenCalledExactlyOnceWith(MODS[2]);
  });

  test("give way to as many placeholder rows as asked while loading", () => {
    renderTable({ loading: true });

    expect(screen.getByRole("table").getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByText("Sodium")).toBeNull();
    expect(screen.getAllByRole("row")).toHaveLength(5);
  });
});

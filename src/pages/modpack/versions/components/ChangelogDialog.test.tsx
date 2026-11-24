import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { PackChange, PackChangelog, PackRelease } from "@/lib/releases";
import { renderWith } from "@/test/render";
import { ChangelogDialog } from "./ChangelogDialog";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const RELEASED = "2026-11-08T10:00:00Z";

function changeOf(name: string, more: Partial<PackChange> = {}): PackChange {
  return {
    projectId: name.length * 1000 + name.charCodeAt(0),
    name,
    url: null,
    iconUrl: null,
    label: `${name.toLowerCase()}-1.0.0`,
    previousLabel: null,
    disabled: false,
    ...more,
  };
}

function releaseWith(
  changelog: Partial<PackChangelog>,
  releasedAt: string | null = RELEASED,
): PackRelease {
  return {
    version: "1.8.0",
    releasedAt,
    minecraftVersion: "1.21.1",
    modLoader: { name: "neoforge", version: "21.1.249" },
    changelog: {
      previousVersion: "1.7.0",
      added: [],
      updated: [],
      removed: [],
      notes: null,
      ...changelog,
    },
  } as PackRelease;
}

function renderDialog(
  release: PackRelease,
  installed: string | null = null,
  latest: string | null = null,
) {
  const onClose = vi.fn();
  const rendered = renderWith(
    <ChangelogDialog
      release={release}
      installed={installed}
      latest={latest}
      onClose={onClose}
    />,
    { link_open: null },
  );
  return { ...rendered, onClose };
}

function groupOf(title: string): HTMLElement {
  const section = screen
    .getByRole("heading", { name: new RegExp(`^${title}`) })
    .closest("section");
  if (!section) throw new Error(`No group is titled ${title}`);
  return section;
}

describe("ChangelogDialog, the heading", () => {
  test("says when the version came out and what it is compared with", () => {
    renderDialog(releaseWith({}));

    expect(screen.getByText("Version 1.8.0")).toBeTruthy();
    expect(
      screen.getByText(
        `Released ${new Date(RELEASED).toLocaleDateString()}, changes since 1.7.0`,
      ),
    ).toBeTruthy();
  });

  test("leaves out the date it was not given", () => {
    renderDialog(releaseWith({}, null));

    expect(screen.getByText("Changes since 1.7.0")).toBeTruthy();
  });

  test("says that the first version has nothing to be compared with", () => {
    renderDialog(releaseWith({ previousVersion: null }, null));

    expect(screen.getByText("The first version")).toBeTruthy();
    expect(
      screen.getByText(
        "The first version. There is nothing to compare it with.",
      ),
    ).toBeTruthy();
    expect(
      screen.queryByText("No mod was added, updated or removed."),
    ).toBeNull();
  });

  test("marks the version that is installed and the newest one", () => {
    const first = renderDialog(releaseWith({}), "1.8.0", "1.9.0");
    expect(screen.getByText("Installed")).toBeTruthy();
    expect(screen.queryByText("Latest")).toBeNull();
    first.unmount();

    renderDialog(releaseWith({}), "1.7.0", "1.8.0");
    expect(screen.getByText("Latest")).toBeTruthy();
    expect(screen.queryByText("Installed")).toBeNull();
  });
});

describe("ChangelogDialog, the changes", () => {
  test("says so when a version changed no mod", () => {
    renderDialog(releaseWith({}));

    expect(
      screen.getByText("No mod was added, updated or removed."),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: /^Added/ })).toBeNull();
  });

  test("lists what was added, updated and removed, each with its count", () => {
    renderDialog(
      releaseWith({
        added: [changeOf("Jade"), changeOf("Sodium")],
        removed: [changeOf("Optifine")],
      }),
    );

    expect(within(groupOf("Added")).getAllByRole("listitem")).toHaveLength(2);
    expect(groupOf("Added").textContent).toContain("Added2");
    expect(within(groupOf("Removed")).getByText("optifine-1.0.0")).toBeTruthy();
    expect(screen.queryByRole("heading", { name: /^Updated/ })).toBeNull();
    expect(
      screen.queryByText("No mod was added, updated or removed."),
    ).toBeNull();
  });

  test("shows only the part of the file name an update changed", () => {
    renderDialog(
      releaseWith({
        updated: [
          changeOf("Sodium", {
            label: "sodium-neoforge-0.6.1",
            previousLabel: "sodium-neoforge-0.6.0",
          }),
        ],
      }),
    );
    const row = within(groupOf("Updated")).getByRole("listitem");

    expect(within(row).getByText("0.6.0")).toBeTruthy();
    expect(within(row).getByText("0.6.1")).toBeTruthy();
    expect(within(row).queryByText(/sodium-neoforge/)).toBeNull();
  });

  test("marks a file that ships switched off, but not one whose switch is the change", () => {
    renderDialog(
      releaseWith({
        added: [changeOf("Jade", { disabled: true })],
        updated: [
          changeOf("Sodium", {
            label: "Disabled",
            previousLabel: "Enabled",
            disabled: true,
          }),
        ],
      }),
    );

    expect(within(groupOf("Added")).getByText("Disabled")).toBeTruthy();
    expect(within(groupOf("Updated")).getAllByText("Disabled")).toHaveLength(1);
    expect(within(groupOf("Updated")).getByText("Enabled")).toBeTruthy();
  });

  test("opens the page of a mod that has a web address, and of no other", async () => {
    const { user, backend } = renderDialog(
      releaseWith({
        added: [
          changeOf("Jade", {
            url: "https://www.curseforge.com/minecraft/mc-mods/jade",
          }),
          changeOf("Sodium", { url: "file:///C:/sodium" }),
        ],
      }),
    );

    expect(screen.queryByRole("button", { name: "Sodium" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Jade" }));

    await waitFor(() =>
      expect(backend.argsOf("link_open")).toEqual([
        { url: "https://www.curseforge.com/minecraft/mc-mods/jade" },
      ]),
    );
  });
});

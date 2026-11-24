import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Changelog } from "@/hooks/use-version-changelog";
import { SERVED_FILE } from "@/test/content";
import { renderWith } from "@/test/render";
import { VersionChangelogDialog } from "./version-changelog-dialog";

const NO_CHANGELOG = "The author wrote no changelog for this version.";

function renderDialog(change: Partial<Changelog> = {}, installed = false) {
  const onClose = vi.fn();
  const changelog: Changelog = {
    file: SERVED_FILE,
    text: null,
    loading: false,
    failure: null,
    ...change,
  };
  const rendered = renderWith(
    <VersionChangelogDialog
      name="Just Enough Items"
      version="19.21.0.247"
      installed={installed}
      changelog={changelog}
      onClose={onClose}
    />,
  );
  return { ...rendered, onClose };
}

function dialog(): HTMLElement {
  return screen.getByRole("dialog", {
    name: /^Just Enough Items 19\.21\.0\.247/,
  });
}

describe("VersionChangelogDialog", () => {
  test("names the version with its release type and the file it is", () => {
    renderDialog({ file: { ...SERVED_FILE, releaseType: "beta" } });

    expect(within(dialog()).getByText("Beta")).toBeTruthy();
    expect(within(dialog()).queryByText("Installed")).toBeNull();
    expect(
      within(dialog()).getByText(
        /^jei-1\.21\.1-neoforge-19\.21\.0\.247\.jar · /,
      ),
    ).toBeTruthy();
    expect(within(dialog()).queryByText(/Released/)).toBeNull();
  });

  test("marks the installed version and says when a dated one came out", () => {
    renderDialog(
      { file: { ...SERVED_FILE, publishedAt: "2026-03-14T10:00:00Z" } },
      true,
    );

    expect(within(dialog()).getByText("Installed")).toBeTruthy();
    expect(within(dialog()).getByText(/^Released .+ · jei-/)).toBeTruthy();
  });

  test("holds the place of the changelog while it is being asked for", () => {
    const { container } = renderDialog({ loading: true });

    expect(within(dialog()).queryByText(NO_CHANGELOG)).toBeNull();
    expect(
      container.ownerDocument.querySelector("[aria-busy='true']"),
    ).not.toBeNull();
  });

  test("says why the changelog could not be read", () => {
    renderDialog({ failure: "The site could not be asked." });

    expect(
      within(dialog()).getByText("The site could not be asked."),
    ).toBeTruthy();
    expect(within(dialog()).queryByText(NO_CHANGELOG)).toBeNull();
  });

  test("shows what the author wrote", () => {
    renderDialog({ text: "<p>Fixed a crash on start.</p>" });

    expect(within(dialog()).getByText("Fixed a crash on start.")).toBeTruthy();
    expect(within(dialog()).queryByText(NO_CHANGELOG)).toBeNull();
  });

  test("says so when the author wrote nothing", () => {
    renderDialog({ text: "" });

    expect(within(dialog()).getByText(NO_CHANGELOG)).toBeTruthy();
  });

  test("closes on Escape", async () => {
    const { user, onClose } = renderDialog();

    await user.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalledOnce();
  });
});

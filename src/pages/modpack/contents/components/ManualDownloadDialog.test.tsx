import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ContentFile, ContentPlan } from "@/lib/contents";
import { BLOCKED_FILE, JEI_PLAN, TWIN_FILE } from "@/test/content";
import { renderWith } from "@/test/render";
import { ManualDownloadDialog } from "./ManualDownloadDialog";

const PLAN: ContentPlan = { ...JEI_PLAN, file: BLOCKED_FILE };

function renderDialog(
  plan: ContentPlan,
  onInstallElsewhere?: (file: ContentFile) => void,
  blocked = false,
) {
  return renderWith(
    <ManualDownloadDialog
      instance="pack"
      plan={plan}
      blocked={blocked}
      onInstallElsewhere={onInstallElsewhere}
      onClose={() => undefined}
    />,
    { link_open: null, content_folder_open: null },
  );
}

describe("ManualDownloadDialog", () => {
  test("installs the same file from Modrinth when Modrinth has it", async () => {
    const onInstallElsewhere = vi.fn();
    const { user } = renderDialog(
      { ...PLAN, elsewhere: TWIN_FILE },
      onInstallElsewhere,
    );

    expect(
      screen.getByText("The same file is available on Modrinth."),
    ).toBeTruthy();
    await user.click(
      screen.getByRole("button", { name: "Install from Modrinth" }),
    );

    expect(onInstallElsewhere).toHaveBeenCalledWith(TWIN_FILE);
  });

  test("holds the offer back while another install runs", () => {
    renderDialog({ ...PLAN, elsewhere: TWIN_FILE }, vi.fn(), true);

    const button = screen.getByRole("button", {
      name: "Install from Modrinth",
    });
    expect(button).toHaveProperty("disabled", true);
  });

  test("offers only the manual steps when Modrinth does not have the file", () => {
    renderDialog(PLAN, vi.fn());

    expect(screen.queryByRole("button", { name: /Install from/ })).toBeNull();
    expect(screen.queryByText("Or download it manually:")).toBeNull();
    expect(
      screen.getByRole("heading", { name: "Cannot download from CurseForge" }),
    ).toBeTruthy();
  });

  test("leaves the offer out where nothing can install it", () => {
    renderDialog({ ...PLAN, elsewhere: TWIN_FILE });

    expect(screen.queryByRole("button", { name: /Install from/ })).toBeNull();
  });

  test("opens the file's page and the instance's folder", async () => {
    const { user, backend } = renderDialog({
      ...PLAN,
      replaces: "mods/jei-1.21.1-neoforge-19.20.0.241.jar",
    });

    expect(
      screen.getByText("jei-1.21.1-neoforge-19.20.0.241.jar"),
    ).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Open page" }));
    await user.click(screen.getByRole("button", { name: "Open folder" }));

    await waitFor(() =>
      expect(backend.argsOf("content_folder_open")).toEqual([
        { instance: "pack", folder: "mods" },
      ]),
    );
    expect(backend.argsOf("link_open")).toEqual([
      { url: BLOCKED_FILE.pageUrl },
    ]);
  });
});

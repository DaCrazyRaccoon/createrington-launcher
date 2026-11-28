import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { AvailableUpdate } from "@/lib/update";
import { renderWith } from "@/test/render";
import { RequiredUpdateScreen } from "./RequiredUpdateScreen";

const OFFERED: AvailableUpdate = {
  version: "0.5.1",
  manual: false,
  state: { status: "offered" },
};

const INSTALLING: AvailableUpdate = {
  ...OFFERED,
  state: {
    status: "installing",
    progress: { downloaded: 5_000_000, total: 10_000_000, whole: false },
  },
};

const FAILED: AvailableUpdate = {
  ...OFFERED,
  state: { status: "failed", error: "No space left.", downloadHelps: true },
};

const UNSAFE: AvailableUpdate = {
  ...OFFERED,
  state: {
    status: "failed",
    error: "The update failed its safety check and was not installed.",
    downloadHelps: false,
  },
};

const SAVING: AvailableUpdate = {
  ...OFFERED,
  state: {
    status: "saving",
    progress: { downloaded: 5_000_000, total: 10_000_000, whole: false },
  },
};

const SAVED: AvailableUpdate = {
  ...OFFERED,
  state: { status: "saved", folder: "/home/player/Downloads" },
};

const NOT_FOUND =
  "The update could not be found. Check your connection and try again.";
const MANUAL =
  "This launcher cannot replace itself. Install the downloaded package over it, then open it again.";

function renderScreen(change: Partial<LauncherUpdate>) {
  const update: LauncherUpdate = {
    available: OFFERED,
    required: true,
    checking: false,
    holding: false,
    install: vi.fn(),
    download: vi.fn(),
    stop: vi.fn(),
    recheck: vi.fn(),
    ...change,
  };
  return {
    ...renderWith(<RequiredUpdateScreen info={null} update={update} />),
    update,
  };
}

function button(name: string) {
  return screen.getByRole("button", { name });
}

describe("RequiredUpdateScreen", () => {
  test("waits while the update is looked for", () => {
    renderScreen({ available: null, checking: true });

    expect(button("Looking for the update")).toHaveProperty("disabled", true);
    expect(screen.queryByText(NOT_FOUND)).toBeNull();
  });

  test("says the update was not found and looks again on Try again", async () => {
    const { user, update } = renderScreen({ available: null });

    expect(screen.getByText(NOT_FOUND)).toBeTruthy();
    await user.click(button("Try again"));

    expect(update.recheck).toHaveBeenCalledOnce();
  });

  test("installs the update it found", async () => {
    const { user, update } = renderScreen({});

    await user.click(button("Update to 0.5.1"));

    expect(update.install).toHaveBeenCalledOnce();
    expect(
      screen.queryByRole("button", { name: "Download the installer" }),
    ).toBeNull();
    expect(screen.queryByText(/is available/)).toBeNull();
  });

  test("names the download of an update the launcher cannot install itself", () => {
    renderScreen({ available: { ...OFFERED, manual: true } });

    expect(button("Download 0.5.1")).toHaveProperty("disabled", false);
    expect(screen.getByText(MANUAL)).toBeTruthy();
  });

  test("shows how far an installing update is", () => {
    renderScreen({ available: INSTALLING });

    expect(button("Updating")).toHaveProperty("disabled", true);
    expect(screen.getByText("5 of 10 MB")).toBeTruthy();
  });

  test("says why the update failed and offers it again or as a download", async () => {
    const { user, update } = renderScreen({ available: FAILED });

    expect(screen.getByText("No space left.")).toBeTruthy();
    await user.click(button("Try again"));
    await user.click(button("Download the installer"));

    expect(update.install).toHaveBeenCalledOnce();
    expect(update.download).toHaveBeenCalledOnce();
  });

  test("offers no download of an update that failed its safety check", () => {
    renderScreen({ available: UNSAFE });

    expect(
      screen.getByText(
        "The update failed its safety check and was not installed.",
      ),
    ).toBeTruthy();
    expect(button("Try again")).toHaveProperty("disabled", false);
    expect(
      screen.queryByRole("button", { name: "Download the installer" }),
    ).toBeNull();
  });

  test("shows how far the download of the installer is", () => {
    renderScreen({ available: SAVING });

    expect(button("Downloading")).toHaveProperty("disabled", true);
    expect(screen.getByText("5 of 10 MB")).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Download the installer" }),
    ).toBeNull();
  });

  test("says where the downloaded installer is and what to do with it", () => {
    renderScreen({ available: SAVED });

    expect(
      screen.getByText(
        "The installer is in /home/player/Downloads. Run it to update.",
      ),
    ).toBeTruthy();
    expect(button("Update to 0.5.1")).toHaveProperty("disabled", false);
  });

  test("says where the downloaded package is for a launcher that cannot install it itself", () => {
    renderScreen({ available: { ...SAVED, manual: true } });

    expect(
      screen.getByText(
        "The package is in /home/player/Downloads. Install it over this launcher.",
      ),
    ).toBeTruthy();
    expect(button("Download 0.5.1")).toHaveProperty("disabled", false);
  });

  test("keeps Download for a failed update the launcher cannot install itself", () => {
    renderScreen({ available: { ...FAILED, manual: true } });

    expect(button("Download 0.5.1")).toBeTruthy();
    expect(screen.getByText("No space left.")).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Download the installer" }),
    ).toBeNull();
  });
});

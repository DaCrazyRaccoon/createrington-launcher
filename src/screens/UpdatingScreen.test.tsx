import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { lastSpoken } from "@/lib/announce";
import type { UpdateDownload } from "@/lib/update";
import { renderWith } from "@/test/render";
import { UpdatingScreen } from "./UpdatingScreen";

const UPDATE: LauncherUpdate = {
  available: {
    version: "0.5.1",
    manual: false,
    state: { status: "offered" },
  },
  required: false,
  checking: false,
  holding: false,
  install: () => undefined,
  download: () => undefined,
  stop: vi.fn(),
  recheck: () => undefined,
};

const MB = 1024 * 1024;

function screenWith(progress: UpdateDownload | null) {
  return (
    <UpdatingScreen
      info={null}
      update={UPDATE}
      version="0.5.1"
      progress={progress}
    />
  );
}

function bar(): HTMLElement {
  return screen.getByRole("progressbar");
}

describe("UpdatingScreen", () => {
  test("names the version and waits for the download to start", () => {
    renderWith(screenWith(null));

    expect(
      screen.getByRole("heading", { name: "Updating to 0.5.1" }),
    ).toBeTruthy();
    expect(bar().getAttribute("aria-valuetext")).toBe("Starting the download");
    expect(bar().getAttribute("aria-valuenow")).toBe("0");
  });

  test("shows how much of the update is downloaded and says so aloud", () => {
    renderWith(
      screenWith({ downloaded: 5 * MB, total: 10 * MB, whole: false }),
    );

    expect(screen.getByText("5 of 10 MB")).toBeTruthy();
    expect(bar().getAttribute("aria-valuenow")).toBe("50");
    expect(lastSpoken().text).toBe("Downloading the update, 50 percent");
  });

  test("counts megabytes only while the size of the update is unknown", () => {
    renderWith(screenWith({ downloaded: 5 * MB, total: null, whole: false }));

    expect(screen.getByText("5 MB")).toBeTruthy();
    expect(bar().getAttribute("aria-valuenow")).toBe("0");
  });

  test("says the update is being installed once all of it is downloaded", () => {
    renderWith(
      screenWith({ downloaded: 10 * MB, total: 10 * MB, whole: true }),
    );

    expect(screen.getByText("Installing the update")).toBeTruthy();
    expect(bar().getAttribute("aria-valuenow")).toBe("100");
    expect(lastSpoken().text).toBe("Installing the update");
  });

  test("lets the player go on without the update while it downloads", async () => {
    const { user } = renderWith(
      screenWith({ downloaded: 5 * MB, total: 10 * MB, whole: false }),
    );

    await user.click(screen.getByRole("button", { name: "Update later" }));

    expect(UPDATE.stop).toHaveBeenCalledOnce();
  });

  test("offers no way out after a download whose size was never told", () => {
    renderWith(screenWith({ downloaded: 10 * MB, total: null, whole: true }));

    expect(screen.getByText("Installing the update")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Update later" })).toBeNull();
  });

  test("offers no way out once the update is downloaded and installs", () => {
    renderWith(
      screenWith({ downloaded: 10 * MB, total: 10 * MB, whole: true }),
    );

    expect(screen.queryByRole("button", { name: "Update later" })).toBeNull();
  });

  test("keeps the quiet offer and the log folder link away while it updates", () => {
    renderWith(screenWith(null));

    expect(screen.queryByText(/is available/)).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Open the log folder" }),
    ).toBeNull();
  });
});

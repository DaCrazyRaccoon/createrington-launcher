import { act, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderWith } from "@/test/render";
import { InstancesFailedScreen } from "./InstancesFailedScreen";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const NO_UPDATE: LauncherUpdate = {
  available: null,
  required: false,
  checking: false,
  holding: false,
  install: () => undefined,
  download: () => undefined,
  stop: () => undefined,
  recheck: () => undefined,
};

const LOCKED = { kind: "disk", message: "The instances folder is locked." };
const DENIED = { kind: "io", message: "The folder could not be opened." };

function renderScreen(onRetry: () => Promise<void>, commands: Commands = {}) {
  return renderWith(
    <InstancesFailedScreen
      info={null}
      update={NO_UPDATE}
      failure={LOCKED}
      onRetry={onRetry}
    />,
    commands,
  );
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("InstancesFailedScreen", () => {
  test("reads out why the instances could not be listed", () => {
    renderScreen(() => Promise.resolve());

    expect(
      screen.getByRole("heading", { name: "Instances unavailable" }),
    ).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toBe(
      "The instances folder is locked.",
    );
  });

  test("tries once while a retry is under way and offers it again afterwards", async () => {
    const retried = deferred<void>();
    const onRetry = vi.fn(() => retried.promise);
    const { user } = renderScreen(onRetry);

    await user.click(screen.getByRole("button", { name: "Try again" }));

    const trying = screen.getByRole("button", { name: "Trying again" });
    expect(trying).toHaveProperty("disabled", true);
    await user.click(trying);
    expect(onRetry).toHaveBeenCalledOnce();

    await act(async () => retried.resolve());

    expect(screen.getByRole("button", { name: "Try again" })).toHaveProperty(
      "disabled",
      false,
    );
  });

  test("opens the data folder", async () => {
    const { user, backend } = renderScreen(() => Promise.resolve(), {
      data_open: null,
    });

    await user.click(
      screen.getByRole("button", { name: "Open the data folder" }),
    );

    await waitFor(() => expect(backend.argsOf("data_open")).toHaveLength(1));
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("says so when the data folder could not be opened", async () => {
    const { user } = renderScreen(() => Promise.resolve(), {
      data_open: fails(DENIED),
    });

    await user.click(
      screen.getByRole("button", { name: "Open the data folder" }),
    );

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(DENIED));
  });
});

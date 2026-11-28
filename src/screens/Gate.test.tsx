import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { AvailableUpdate } from "@/lib/update";
import { renderWith } from "@/test/render";
import { Gate } from "./Gate";

const OFFER: AvailableUpdate = {
  version: "0.5.1",
  manual: false,
  state: { status: "offered" },
};

function updateWith(change: Partial<LauncherUpdate> = {}): LauncherUpdate {
  return {
    available: OFFER,
    required: false,
    checking: false,
    holding: false,
    install: vi.fn(),
    download: vi.fn(),
    stop: vi.fn(),
    recheck: vi.fn(),
    ...change,
  };
}

function renderGate(update: LauncherUpdate, loading = false) {
  return renderWith(
    <Gate
      info={{ version: "0.5.0", channel: "staging", apiBaseUrl: "" }}
      update={update}
      loading={loading}
    >
      <p>Sign in</p>
    </Gate>,
    { logs_open: null },
  );
}

describe("Gate", () => {
  test("offers a newer launcher and installs it on Update", async () => {
    const update = updateWith();
    const { user } = renderGate(update);

    expect(screen.getByText("Version 0.5.1 is available")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Update" }));

    expect(update.install).toHaveBeenCalledOnce();
  });

  test("keeps the offer away while the update is required", () => {
    renderGate(updateWith({ required: true }));

    expect(screen.queryByText(/is available/)).toBeNull();
    expect(screen.getByText("Sign in")).toBeTruthy();
  });

  test("keeps a quiet offer away while the window is still loading", () => {
    renderGate(updateWith(), true);

    expect(screen.queryByText(/is available/)).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Open the log folder" }),
    ).toBeNull();
  });

  test("shows an update that is installing as a disabled Updating", () => {
    const state = { status: "installing", progress: null } as const;
    renderGate(updateWith({ available: { ...OFFER, state } }), true);

    const button = screen.getByRole("button", { name: "Updating" });
    expect(button).toHaveProperty("disabled", true);
  });

  test("reads a failed update out as an alert", () => {
    const state = {
      status: "failed",
      error: "No space left.",
      downloadHelps: true,
    } as const;
    renderGate(updateWith({ available: { ...OFFER, state } }));

    expect(screen.getByRole("alert").textContent).toBe("No space left.");
  });

  test("shows an update that is downloaded for the player as a disabled Downloading", () => {
    const state = { status: "saving", progress: null } as const;
    renderGate(updateWith({ available: { ...OFFER, manual: true, state } }));

    const button = screen.getByRole("button", { name: "Downloading" });
    expect(button).toHaveProperty("disabled", true);
  });

  test("says where a downloaded update is", () => {
    const state = {
      status: "saved",
      folder: "/home/player/Downloads",
    } as const;
    renderGate(updateWith({ available: { ...OFFER, manual: true, state } }));

    expect(screen.getByRole("status").textContent).toBe(
      "The package is in /home/player/Downloads. Install it over this launcher.",
    );
    expect(screen.getByRole("button", { name: "Update" })).toHaveProperty(
      "disabled",
      false,
    );
  });

  test("names the version and channel and opens the log folder", async () => {
    const { user, backend } = renderGate(updateWith({ available: null }));

    expect(screen.getByText("v0.5.0 · preview")).toBeTruthy();
    await user.click(
      screen.getByRole("button", { name: "Open the log folder" }),
    );

    await waitFor(() => expect(backend.argsOf("logs_open")).toHaveLength(1));
  });
});

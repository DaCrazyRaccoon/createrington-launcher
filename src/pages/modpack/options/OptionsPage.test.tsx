import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Modpack } from "@/lib/modpack";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { renderWith } from "@/test/render";
import { OptionsPage } from "./OptionsPage";

const MODPACK: Modpack = {
  name: "Createrington",
  icon: "",
  fallbackIcon: "",
  picture: "",
  lightPicture: "",
  wordmark: "",
  branded: false,
};

const ACTION = { busy: false, playing: false } as unknown as MainAction;

const SHARE = {
  state: { status: "idle" },
  share: () => undefined,
  reset: () => undefined,
} as LogShare;

const NOTHING_READ = {
  stored: null,
  failed: false,
  error: null,
  draft: {
    values: null,
    changed: false,
    saving: false,
    refusal: null,
    flashes: 0,
  },
  retry: () => undefined,
} as unknown as OptionsForm;

function renderPage(form: Partial<OptionsForm>) {
  return renderWith(
    <OptionsPage
      instance="pack"
      modpack={MODPACK}
      action={ACTION}
      form={{ ...NOTHING_READ, ...form }}
      launcherMb={null}
      share={SHARE}
      gameElsewhere={false}
    />,
  );
}

describe("OptionsPage", () => {
  test("says in the words Rust gave that the options could not be read, and reads them again", async () => {
    const retry = vi.fn();
    const { user } = renderPage({
      failed: true,
      error: { kind: "settings-unreadable", message: "The file is damaged." },
      retry,
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "The file is damaged.",
    );
    expect(
      screen.queryByRole("switch", { name: "Content management" }),
    ).toBeNull();

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("keeps the folder, repair and removal of the instance next to the problem", () => {
    renderPage({ failed: true, error: new Error("x") });

    expect(screen.getByRole("alert").textContent).toContain(
      "The options of this instance could not be read.",
    );
    expect(screen.getByRole("button", { name: "Open" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Repair" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Remove" })).toBeTruthy();
  });

  test("shows no problem while the options are being read", () => {
    renderPage({});

    expect(screen.queryByRole("alert")).toBeNull();
    expect(
      screen
        .getByRole("switch", { name: "Content management" })
        .hasAttribute("disabled"),
    ).toBe(true);
  });
});

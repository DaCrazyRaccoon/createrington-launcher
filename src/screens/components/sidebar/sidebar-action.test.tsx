import { i18n } from "@lingui/core";
import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import { BANNED_HINT, PLAYING_HINT } from "@/lib/main-action";
import { renderWith } from "@/test/render";
import { SidebarAction } from "./sidebar-action";

interface Setup {
  action?: Partial<MainAction>;
  collapsed?: boolean;
  blocked?: boolean;
}

function renderAction({
  action = {},
  collapsed = false,
  blocked = false,
}: Setup = {}) {
  const run = vi.fn();
  const onStop = vi.fn();
  const state = {
    action: "play",
    label: "Play",
    refusal: null,
    progress: null,
    busy: false,
    working: false,
    playing: false,
    backingUp: false,
    run,
    ...action,
  } as MainAction;
  const rendered = renderWith(
    <SidebarAction
      action={state}
      collapsed={collapsed}
      blocked={blocked}
      onStop={onStop}
    />,
  );
  return { ...rendered, run, onStop };
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

describe("SidebarAction", () => {
  test("runs the main action under its label", async () => {
    const { user, run, onStop } = renderAction();

    await user.click(button("Play"));

    expect(run).toHaveBeenCalledOnce();
    expect(onStop).not.toHaveBeenCalled();
  });

  test("stops the game while it runs, although the instance is busy", async () => {
    const { user, run, onStop } = renderAction({
      action: { label: "Stop", playing: true, busy: true },
    });

    await user.click(button("Stop"));

    expect(onStop).toHaveBeenCalledOnce();
    expect(run).not.toHaveBeenCalled();
  });

  test("waits while the instance is busy with something else or backs up", () => {
    const busy = renderAction({ action: { label: "Installing", busy: true } });
    expect(button("Installing").disabled).toBe(true);
    busy.unmount();

    renderAction({ action: { backingUp: true } });

    expect(button("Play").disabled).toBe(true);
  });

  test("shows how far the work is in place of the button", () => {
    renderAction({
      action: {
        working: true,
        progress: {
          label: "Downloading",
          done: 30,
          total: 120,
          filesDone: 0,
          filesTotal: 0,
        },
      },
    });

    expect(screen.getByText("25%")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  test("does nothing for a banned player and says why", async () => {
    const { user, run } = renderAction({ action: { refusal: "banned" } });

    expect(button("Play").getAttribute("aria-disabled")).toBe("true");
    await user.hover(button("Play"));
    expect((await screen.findByRole("tooltip")).textContent).toBe(
      i18n._(BANNED_HINT),
    );

    await user.click(button("Play"));
    expect(run).not.toHaveBeenCalled();
  });

  test("is held while another instance plays and says so", async () => {
    const { user } = renderAction({ blocked: true });
    const held = button("Play");

    expect(held.disabled).toBe(true);
    if (!held.parentElement) throw new Error("the button has no wrapper");
    await user.hover(held.parentElement);

    expect((await screen.findByRole("tooltip")).textContent).toBe(
      i18n._(PLAYING_HINT),
    );
  });

  test("keeps its label as its name when it is collapsed to an icon", async () => {
    const { user, run } = renderAction({
      action: { action: "install", label: "Install" },
      collapsed: true,
    });

    expect(button("Install").textContent).toBe("");
    await user.click(button("Install"));

    expect(run).toHaveBeenCalledOnce();
  });
});

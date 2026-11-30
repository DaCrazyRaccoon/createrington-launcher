import { act, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { Navigation } from "@/hooks/use-navigation";
import { chooseFrame } from "@/lib/frame";
import type { Commands } from "@/test/backend";
import { renderWith } from "@/test/render";
import { TitleBar } from "./title-bar";

const WINDOW_COMMANDS: Commands = {
  "plugin:window|minimize": null,
  "plugin:window|toggle_maximize": null,
  "plugin:window|close": null,
};

function navigationWith(change: Partial<Navigation>): Navigation {
  return {
    canGoBack: false,
    canGoForward: false,
    back: () => undefined,
    forward: () => undefined,
    ...change,
  } as Navigation;
}

afterEach(() => {
  act(() => chooseFrame(false));
});

describe("TitleBar with the launcher's own frame", () => {
  test("names the launcher and minimizes, maximizes and closes the window", async () => {
    const { user, backend } = renderWith(<TitleBar />, WINDOW_COMMANDS);

    expect(screen.getByText("Createrington Launcher")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Minimize" }));
    await user.click(screen.getByRole("button", { name: "Maximize" }));
    await user.click(screen.getByRole("button", { name: "Close" }));

    await waitFor(() =>
      expect(backend.argsOf("plugin:window|close")).toHaveLength(1),
    );
    expect(backend.argsOf("plugin:window|minimize")).toHaveLength(1);
    expect(backend.argsOf("plugin:window|toggle_maximize")).toHaveLength(1);
  });

  test("offers Restore once the window is maximized, and follows a resize", async () => {
    const { backend } = renderWith(<TitleBar />, {
      "plugin:window|is_maximized": true,
    });

    expect(await screen.findByRole("button", { name: "Restore" })).toBeTruthy();

    backend.answer("plugin:window|is_maximized", false);
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });

    expect(
      await screen.findByRole("button", { name: "Maximize" }),
    ).toBeTruthy();
  });

  test("has no arrows without a navigation", () => {
    renderWith(<TitleBar />);

    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Forward" })).toBeNull();
  });

  test("goes back and forward only where the history has somewhere to go", async () => {
    const back = vi.fn();
    const forward = vi.fn();
    const { user, rerender } = renderWith(
      <TitleBar navigation={navigationWith({ canGoBack: true, back })} />,
    );

    expect(screen.getByRole("button", { name: "Forward" })).toHaveProperty(
      "disabled",
      true,
    );
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(back).toHaveBeenCalledOnce();

    rerender(
      <TitleBar navigation={navigationWith({ canGoForward: true, forward })} />,
    );

    expect(screen.getByRole("button", { name: "Back" })).toHaveProperty(
      "disabled",
      true,
    );
    await user.click(screen.getByRole("button", { name: "Forward" }));
    expect(forward).toHaveBeenCalledOnce();
  });
});

describe("TitleBar with the frame of the system", () => {
  test("is not drawn when it has nothing of its own to show", () => {
    act(() => chooseFrame(true));
    const { container } = renderWith(<TitleBar />);

    expect(container.querySelector("header")).toBeNull();
  });

  test("keeps the arrows and its tools and leaves the window buttons to the system", () => {
    act(() => chooseFrame(true));
    renderWith(
      <TitleBar navigation={navigationWith({})}>
        <button type="button">Downloads</button>
      </TitleBar>,
    );

    expect(screen.getByRole("button", { name: "Back" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Downloads" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
    expect(screen.queryByText("Createrington Launcher")).toBeNull();
  });

  test("changes with the frame while it is on screen", () => {
    renderWith(
      <TitleBar>
        <button type="button">Downloads</button>
      </TitleBar>,
    );
    expect(screen.getByRole("button", { name: "Close" })).toBeTruthy();

    act(() => chooseFrame(true));

    expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
    expect(screen.getByRole("button", { name: "Downloads" })).toBeTruthy();
  });
});

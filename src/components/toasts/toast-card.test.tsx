import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { FailureToast } from "@/components/toasts/failure-toast";
import { FinishedToast } from "@/components/toasts/finished-toast";
import { renderWith } from "@/test/render";

describe("FailureToast", () => {
  test("says what failed and closes on its X", async () => {
    const onClose = vi.fn();
    const { user } = renderWith(
      <FailureToast
        message="The folder could not be opened."
        onClose={onClose}
      />,
    );

    expect(screen.getByText("The folder could not be opened.")).toBeTruthy();
    expect(screen.getAllByRole("button")).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Close" }));

    expect(onClose).toHaveBeenCalledOnce();
  });

  test("offers its action next to the message without closing by itself", async () => {
    const onClick = vi.fn();
    const onClose = vi.fn();
    const { user } = renderWith(
      <FailureToast
        message="The log could not be shared."
        action={{ label: "Open the log folder", onClick }}
        onClose={onClose}
      />,
    );

    await user.click(
      screen.getByRole("button", { name: "Open the log folder" }),
    );

    expect(onClick).toHaveBeenCalledOnce();
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("FinishedToast", () => {
  test("says what finished, with its description and no detail of its own", () => {
    renderWith(
      <FinishedToast
        title="Cogs & Steam is ready"
        description="Version 1.3.4 is installed."
        onClose={() => undefined}
      />,
    );

    expect(screen.getByText("Cogs & Steam is ready")).toBeTruthy();
    expect(screen.getByText("Version 1.3.4 is installed.")).toBeTruthy();
    expect(screen.getAllByRole("button")).toHaveLength(1);
  });

  test("adds the detail and the action it was given, and closes on its X", async () => {
    const onClick = vi.fn();
    const onClose = vi.fn();
    const { user } = renderWith(
      <FinishedToast
        title="Backed up 2 worlds"
        description="Before the update to 1.3.4."
        detail="3 mods were replaced"
        action={{ label: "Show", onClick }}
        tone="update"
        onClose={onClose}
      />,
    );

    expect(screen.getByText("3 mods were replaced")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Show" }));
    expect(onClick).toHaveBeenCalledOnce();
    expect(onClose).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledOnce();
  });
});

import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ScreenshotRow } from "@/lib/screenshots";
import { renderWith } from "@/test/render";
import { ScreenshotViewer } from "./screenshot-viewer";

const SHOT: ScreenshotRow = {
  thumbnailUrl: "thumbnail.png",
  url: "screenshot.png",
  name: "2026-11-01_12.00.00.png",
  taken: null,
  modifiedAt: 0,
  bytes: 1024,
  thumbnailMade: true,
};

function openViewer() {
  const onDelete = vi.fn(() => Promise.resolve(true));
  const onStep = vi.fn();
  const rendered = renderWith(
    <ScreenshotViewer
      screenshot={SHOT}
      label="November 1"
      when="November 1"
      position={1}
      count={2}
      onStep={onStep}
      onClose={() => undefined}
      onCopy={() => Promise.resolve(true)}
      onDelete={onDelete}
      onReveal={() => undefined}
    />,
  );
  return { ...rendered, onDelete, onStep };
}

describe("ScreenshotViewer, deleting", () => {
  test("asks before it deletes, and names the file", async () => {
    const { user, onDelete } = openViewer();

    await user.click(screen.getByRole("button", { name: "Delete" }));

    const alert = screen.getByRole("alertdialog", {
      name: "Delete screenshot?",
    });
    expect(
      within(alert).getByText(
        "2026-11-01_12.00.00.png is moved to the recycle bin.",
      ),
    ).toBeTruthy();
    expect(onDelete).not.toHaveBeenCalled();
  });

  test("keeps the screenshot on Cancel", async () => {
    const { user, onDelete } = openViewer();
    await user.click(screen.getByRole("button", { name: "Delete" }));

    await user.click(
      within(screen.getByRole("alertdialog")).getByRole("button", {
        name: "Cancel",
      }),
    );

    expect(onDelete).not.toHaveBeenCalled();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("deletes once on Delete", async () => {
    const { user, onDelete } = openViewer();
    await user.click(screen.getByRole("button", { name: "Delete" }));

    await user.click(
      within(screen.getByRole("alertdialog")).getByRole("button", {
        name: "Delete",
      }),
    );

    expect(onDelete).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("an arrow key does not step to the next screenshot while it asks", async () => {
    const { user, onStep } = openViewer();
    await user.click(screen.getByRole("button", { name: "Delete" }));

    await user.keyboard("{ArrowRight}");

    expect(onStep).not.toHaveBeenCalled();
  });
});

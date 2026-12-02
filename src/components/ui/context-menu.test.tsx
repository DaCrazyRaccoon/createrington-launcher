import { useState } from "react";
import { DropdownMenuItem } from "@createrington/ui";
import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, onTestFinished, test, vi } from "vitest";
import { ContextMenu } from "@/components/ui/context-menu";
import type { MenuPoint } from "@/lib/menu-point";
import { renderWith } from "@/test/render";

interface Setup {
  onClose?: () => void;
  onDelete?: () => void;
}

function World({ onClose, onDelete }: Setup) {
  const [at, setAt] = useState<MenuPoint | null>(null);
  return (
    <>
      <button type="button" onClick={() => setAt({ x: 120, y: 80 })}>
        Skyblock
      </button>
      <ContextMenu
        at={at}
        label="Skyblock"
        onClose={() => {
          onClose?.();
          setAt(null);
        }}
      >
        <DropdownMenuItem onSelect={onDelete}>Delete</DropdownMenuItem>
      </ContextMenu>
    </>
  );
}

async function opened(setup: Setup = {}) {
  const rendered = renderWith(<World {...setup} />);
  await rendered.user.click(screen.getByRole("button", { name: "Skyblock" }));
  return rendered;
}

function menuAt(at: MenuPoint | null) {
  return (
    <ContextMenu at={at} label="Skyblock" onClose={() => {}}>
      <DropdownMenuItem>Delete</DropdownMenuItem>
    </ContextMenu>
  );
}

function fadeOutClosedMenus() {
  const computed = window.getComputedStyle;
  const spy = vi
    .spyOn(window, "getComputedStyle")
    .mockImplementation((element, pseudo) =>
      Object.defineProperty(computed(element, pseudo), "animationName", {
        configurable: true,
        get: () =>
          element.matches("[role=menu][data-state=closed]") ? "fade" : "none",
      }),
    );
  onTestFinished(() => spy.mockRestore());
}

function expectFocusInMenu() {
  expect(screen.getByRole("menu").contains(document.activeElement)).toBe(true);
}

describe("ContextMenu", () => {
  test("is closed until it is given a point", () => {
    renderWith(<World />);

    expect(screen.queryByRole("menu")).toBeNull();
  });

  test("opens once it has a point, with what it was given to offer", async () => {
    await opened();

    expect(screen.getByRole("menu")).toBeTruthy();
    expect(screen.getByRole("menuitem", { name: "Delete" })).toBeTruthy();
  });

  test("runs the picked entry and closes", async () => {
    const onDelete = vi.fn();
    const onClose = vi.fn();
    const { user } = await opened({ onDelete, onClose });

    await user.click(screen.getByRole("menuitem", { name: "Delete" }));

    expect(onDelete).toHaveBeenCalledOnce();
    expect(onClose).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).toBeNull();
  });

  test("closes on Escape without running anything", async () => {
    const onDelete = vi.fn();
    const onClose = vi.fn();
    const { user } = await opened({ onDelete, onClose });

    await user.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalledOnce();
    expect(onDelete).not.toHaveBeenCalled();
  });

  test.each([
    ["another point", { x: 300, y: 200 }],
    ["the same point", { x: 120, y: 80 }],
  ])("opens anew at %s while it is open", (_, next) => {
    const { rerender } = renderWith(menuAt({ x: 120, y: 80 }));
    const first = screen.getByRole("menu");

    rerender(menuAt(next));

    expect(first.isConnected).toBe(false);
    expectFocusInMenu();
  });

  test.each([
    ["another point", { x: 300, y: 200 }],
    ["the same point", { x: 120, y: 80 }],
  ])("opens anew at %s while it fades out", (_, next) => {
    fadeOutClosedMenus();
    const { rerender } = renderWith(menuAt({ x: 120, y: 80 }));
    const first = screen.getByRole("menu");

    rerender(menuAt(null));
    expect(first.isConnected).toBe(true);
    expect(first.dataset.state).toBe("closed");
    rerender(menuAt(next));

    expect(first.isConnected).toBe(false);
    expectFocusInMenu();
  });

  test.each(["wheel", "touchmove"])(
    "holds what is behind it still on a %s while it is open",
    (type) => {
      const scrolls = (element: Element) =>
        fireEvent(
          element,
          new Event(type, { bubbles: true, cancelable: true }),
        );
      const { rerender } = renderWith(menuAt(null));
      expect(scrolls(document.body)).toBe(true);

      rerender(menuAt({ x: 120, y: 80 }));
      expect(scrolls(document.body)).toBe(false);
      expect(scrolls(screen.getByRole("menuitem"))).toBe(true);

      rerender(menuAt({ x: 300, y: 200 }));
      expect(scrolls(document.body)).toBe(false);
      expect(scrolls(screen.getByRole("menuitem"))).toBe(true);

      rerender(menuAt(null));
      expect(scrolls(document.body)).toBe(true);
    },
  );

  test("leaves the rest of the window usable while it is open", async () => {
    await opened();

    expect(
      screen.getByRole("button", { name: "Skyblock" }).closest("[aria-hidden]"),
    ).toBeNull();
    expect(document.body.style.pointerEvents).not.toBe("none");
  });
});

import { useRef } from "react";
import { fireEvent, screen } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { CanvasKeys } from "@/lib/viewer-keys";
import { renderWith } from "@/test/render";
import { ViewerShell } from "./viewer-shell";

interface ShellProps {
  previous?: (() => void) | null;
  next?: (() => void) | null;
  onClose?: () => void;
  layered?: boolean;
  keys?: CanvasKeys;
  buttons?: string[];
}

function Shell({
  previous = null,
  next = null,
  onClose = () => undefined,
  layered,
  keys,
  buttons = ["First", "Second", "Last"],
}: ShellProps) {
  const canvas = useRef<CanvasKeys | null>(keys ?? null);
  return (
    <>
      <button>Outside</button>
      <ViewerShell
        label="Picture"
        previous={previous}
        next={next}
        onClose={onClose}
        layered={layered}
        canvas={keys ? canvas : undefined}
      >
        {buttons.map((name) => (
          <button key={name}>{name}</button>
        ))}
        <button disabled>Off</button>
      </ViewerShell>
    </>
  );
}

function canvasKeys(over: Partial<CanvasKeys> = {}) {
  return {
    holdsPointer: vi.fn(() => false),
    letGoJustNow: vi.fn(() => false),
    move: vi.fn(),
    act: vi.fn(),
    ...over,
  } satisfies CanvasKeys;
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("ViewerShell", () => {
  test("is a dialog with its name and takes the focus when it opens", () => {
    renderWith(<Shell />);

    const dialog = screen.getByRole("dialog", { name: "Picture" });
    expect(document.activeElement).toBe(dialog);
  });

  test("Esc closes it", async () => {
    const onClose = vi.fn();
    const { user } = renderWith(<Shell onClose={onClose} />);

    await user.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test("the arrows step to the neighbours it has", async () => {
    const previous = vi.fn();
    const next = vi.fn();
    const { user, rerender } = renderWith(
      <Shell previous={previous} next={next} />,
    );

    await user.keyboard("{ArrowLeft}{ArrowRight}{ArrowRight}");
    expect(previous).toHaveBeenCalledTimes(1);
    expect(next).toHaveBeenCalledTimes(2);

    rerender(<Shell previous={previous} next={null} />);
    await user.keyboard("{ArrowRight}");
    expect(next).toHaveBeenCalledTimes(2);
  });

  test("calls the newest handlers without listening again", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const listen = vi.spyOn(window, "addEventListener");
    const { user, rerender } = renderWith(<Shell onClose={first} />);
    const listened = listen.mock.calls.length;

    rerender(<Shell onClose={second} />);
    await user.keyboard("{Escape}");

    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledTimes(1);
    expect(listen.mock.calls.length).toBe(listened);
  });

  test("Tab goes round its own buttons and never leaves it", async () => {
    const { user } = renderWith(<Shell />);
    const named = (name: string) => screen.getByRole("button", { name });

    await user.tab();
    expect(document.activeElement).toBe(named("First"));
    await user.tab();
    await user.tab();
    expect(document.activeElement).toBe(named("Last"));
    await user.tab();
    expect(document.activeElement).toBe(named("First"));
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(named("Last"));
  });

  test("Tab brings the focus back in from outside", async () => {
    const { user } = renderWith(<Shell />);
    screen.getByRole("button", { name: "Outside" }).focus();

    await user.tab();

    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "First" }),
    );
  });

  test("Tab keeps the focus on the dialog when it has nothing to focus", async () => {
    const { user } = renderWith(<Shell buttons={[]} />);

    await user.tab();

    expect(document.activeElement).toBe(screen.getByRole("dialog"));
  });

  test("takes the focus back when a neighbour appears or goes", () => {
    const { rerender } = renderWith(<Shell next={() => undefined} />);
    const outside = screen.getByRole("button", { name: "Outside" });
    outside.focus();

    rerender(<Shell next={() => undefined} />);
    expect(document.activeElement).toBe(outside);

    rerender(<Shell next={null} />);
    expect(document.activeElement).toBe(screen.getByRole("dialog"));
  });

  test("leaves Esc to whatever already took it", () => {
    const onClose = vi.fn();
    renderWith(<Shell onClose={onClose} />);
    const taken = (event: KeyboardEvent) => event.preventDefault();
    document.addEventListener("keydown", taken, true);

    fireEvent.keyDown(document.body, { key: "Escape", code: "Escape" });
    document.removeEventListener("keydown", taken, true);

    expect(onClose).not.toHaveBeenCalled();
  });

  test("does nothing under a dialog of its own", async () => {
    const onClose = vi.fn();
    const next = vi.fn();
    const keys = canvasKeys();
    const { user } = renderWith(
      <Shell onClose={onClose} next={next} keys={keys} layered />,
    );

    await user.keyboard("{Escape}{ArrowRight}l");

    expect(onClose).not.toHaveBeenCalled();
    expect(next).not.toHaveBeenCalled();
    expect(keys.act).not.toHaveBeenCalled();
  });

  test("stops listening when it closes", async () => {
    const onClose = vi.fn();
    const { user, unmount } = renderWith(<Shell onClose={onClose} />);

    unmount();
    await user.keyboard("{Escape}");

    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("ViewerShell over a canvas", () => {
  test("hands the canvas the action of a key", async () => {
    const keys = canvasKeys();
    const onClose = vi.fn();
    const { user } = renderWith(<Shell keys={keys} onClose={onClose} />);

    await user.keyboard("l[[");

    expect(keys.act).toHaveBeenCalledTimes(2);
    expect(keys.act).toHaveBeenNthCalledWith(1, "lighting");
    expect(keys.act).toHaveBeenNthCalledWith(2, "layer-down");
    expect(keys.move).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test("takes a key of the canvas for itself only when it has a canvas", () => {
    const press = () =>
      fireEvent.keyDown(document.body, { key: "l", code: "KeyL" });
    const without = renderWith(<Shell />);
    expect(press()).toBe(true);
    without.unmount();

    renderWith(<Shell keys={canvasKeys()} />);
    expect(press()).toBe(false);
  });

  test("while the canvas holds the pointer the movement keys go to it, pressed and let go", async () => {
    const keys = canvasKeys({ holdsPointer: vi.fn(() => true) });
    const next = vi.fn();
    const { user } = renderWith(<Shell keys={keys} next={next} />);

    await user.keyboard("{w>}{/w}{ArrowRight}l");

    expect(keys.move).toHaveBeenCalledTimes(2);
    expect(keys.move).toHaveBeenNthCalledWith(1, "KeyW", true);
    expect(keys.move).toHaveBeenNthCalledWith(2, "KeyW", false);
    expect(keys.act).not.toHaveBeenCalled();
    expect(next).not.toHaveBeenCalled();
  });

  test("Esc lets the pointer go and leaves the viewer open", async () => {
    const keys = canvasKeys({ holdsPointer: vi.fn(() => true) });
    const onClose = vi.fn();
    const letGo = vi.fn();
    document.exitPointerLock = letGo;
    const { user } = renderWith(<Shell keys={keys} onClose={onClose} />);

    await user.keyboard("{Escape}");

    expect(letGo).toHaveBeenCalledTimes(1);
    expect(onClose).not.toHaveBeenCalled();
  });

  test("the Esc that arrives right after the browser let go closes nothing", async () => {
    let justNow = true;
    const keys = canvasKeys({ letGoJustNow: vi.fn(() => justNow) });
    const onClose = vi.fn();
    const { user } = renderWith(<Shell keys={keys} onClose={onClose} />);

    await user.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();

    justNow = false;
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

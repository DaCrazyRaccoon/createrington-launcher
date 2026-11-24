import { useState } from "react";
import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { ValueSlider } from "@/components/ui/value-slider";
import { renderWith } from "@/test/render";

interface Setup {
  onChoose?: (value: number) => void;
  onMove?: (value: number) => void;
  disabled?: boolean;
}

function Volume({ onChoose, onMove, disabled }: Setup) {
  const [value, setValue] = useState(4);
  return (
    <ValueSlider
      label="Volume"
      value={value}
      min={0}
      max={10}
      step={1}
      show={(shown) => `${shown} of 10`}
      disabled={disabled}
      onMove={(moved) => {
        onMove?.(moved);
        setValue(moved);
      }}
      onChoose={(chosen) => onChoose?.(chosen)}
    />
  );
}

function thumb(): HTMLElement {
  return screen.getByRole("slider");
}

describe("ValueSlider", () => {
  test("shows the value in the words it was given", () => {
    renderWith(<Volume />);

    expect(screen.getByText("4 of 10")).toBeTruthy();
    expect(thumb().getAttribute("aria-valuenow")).toBe("4");
  });

  test("moves and chooses on one press of an arrow key", async () => {
    const onMove = vi.fn();
    const onChoose = vi.fn();
    const { user } = renderWith(<Volume onMove={onMove} onChoose={onChoose} />);

    thumb().focus();
    await user.keyboard("{ArrowRight}");

    expect(onMove).toHaveBeenCalledExactlyOnceWith(5);
    expect(onChoose).toHaveBeenCalledExactlyOnceWith(5);
    expect(screen.getByText("5 of 10")).toBeTruthy();
  });

  test("moves with a held key and chooses once, where the key was let go", () => {
    const onMove = vi.fn();
    const onChoose = vi.fn();
    renderWith(<Volume onMove={onMove} onChoose={onChoose} />);

    thumb().focus();
    fireEvent.keyDown(thumb(), { key: "ArrowRight" });
    fireEvent.keyDown(thumb(), { key: "ArrowRight", repeat: true });
    fireEvent.keyDown(thumb(), { key: "ArrowRight", repeat: true });
    fireEvent.keyDown(thumb(), { key: "ArrowRight", repeat: true });

    expect(onMove).toHaveBeenCalledTimes(4);
    expect(onChoose).toHaveBeenCalledExactlyOnceWith(5);

    fireEvent.keyUp(thumb(), { key: "ArrowRight" });

    expect(onChoose).toHaveBeenCalledTimes(2);
    expect(onChoose).toHaveBeenLastCalledWith(8);
    expect(screen.getByText("8 of 10")).toBeTruthy();
  });

  test("a key let go after a single press chooses nothing a second time", async () => {
    const onChoose = vi.fn();
    const { user } = renderWith(<Volume onChoose={onChoose} />);

    thumb().focus();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");

    expect(onChoose.mock.calls).toEqual([[3], [2]]);
  });

  test("does not move while it is disabled", async () => {
    const onMove = vi.fn();
    const { user } = renderWith(<Volume disabled onMove={onMove} />);

    thumb().focus();
    await user.keyboard("{ArrowRight}");

    expect(onMove).not.toHaveBeenCalled();
    expect(screen.getByText("4 of 10")).toBeTruthy();
  });
});

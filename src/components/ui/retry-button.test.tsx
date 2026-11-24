import { act, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { RetryButton } from "@/components/ui/retry-button";
import { renderWith } from "@/test/render";

const NOW = new Date(2026, 10, 24, 12, 0, 0).getTime();

function pass(ms: number) {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function button(): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button");
}

describe("RetryButton", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  test("tries again at once when there is nothing to wait for", () => {
    const onClick = vi.fn();
    renderWith(<RetryButton at={null} onClick={onClick} />);

    expect(button().textContent).toBe("Try again");
    fireEvent.click(button());

    expect(onClick).toHaveBeenCalledOnce();
  });

  test("counts the seconds down and holds the click until they are over", () => {
    const onClick = vi.fn();
    renderWith(<RetryButton at={NOW + 3000} onClick={onClick} />);

    expect(button().textContent).toBe("Try again in 3 s");
    expect(button().disabled).toBe(true);
    fireEvent.click(button());
    expect(onClick).not.toHaveBeenCalled();

    pass(1000);
    expect(button().textContent).toBe("Try again in 2 s");
    pass(1000);
    expect(button().textContent).toBe("Try again in 1 s");
    pass(1000);

    expect(button().textContent).toBe("Try again");
    expect(button().disabled).toBe(false);
    fireEvent.click(button());
    expect(onClick).toHaveBeenCalledOnce();
  });

  test("stops ticking once the wait is over", () => {
    renderWith(<RetryButton at={NOW + 2000} onClick={() => undefined} />);

    pass(2000);

    expect(vi.getTimerCount()).toBe(0);
  });

  test("does not wait for a moment that has already passed", () => {
    renderWith(<RetryButton at={NOW - 1000} onClick={() => undefined} />);

    expect(button().textContent).toBe("Try again");
    expect(button().disabled).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  test("starts over from the clock when it is given a later moment", () => {
    const { rerender } = renderWith(
      <RetryButton at={NOW + 2000} onClick={() => undefined} />,
    );
    pass(2000);
    expect(button().disabled).toBe(false);

    vi.setSystemTime(NOW + 60_000);
    rerender(<RetryButton at={NOW + 65_000} onClick={() => undefined} />);

    expect(button().textContent).toBe("Try again in 5 s");
    expect(button().disabled).toBe(true);
    pass(5000);
    expect(button().textContent).toBe("Try again");
  });

  test("counts a long wait in minutes", () => {
    renderWith(<RetryButton at={NOW + 90_000} onClick={() => undefined} />);

    expect(button().textContent).toBe("Try again in 2 min");
  });
});

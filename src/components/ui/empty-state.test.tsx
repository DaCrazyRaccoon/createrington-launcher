import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { renderWith } from "@/test/render";

const LOCKED = { kind: "disk", message: "The saves folder is locked." };

describe("ErrorState", () => {
  test("reads out the words Rust gave for the failure", () => {
    renderWith(
      <ErrorState error={LOCKED} onRetry={() => undefined}>
        The worlds could not be read.
      </ErrorState>,
    );

    expect(screen.getByRole("alert").textContent).toContain(
      "The saves folder is locked.",
    );
    expect(screen.queryByText("The worlds could not be read.")).toBeNull();
  });

  test("falls back to its own words for a failure Rust did not name", () => {
    renderWith(
      <ErrorState error={new Error("boom")} onRetry={() => undefined}>
        The worlds could not be read.
      </ErrorState>,
    );

    expect(screen.getByRole("alert").textContent).toContain(
      "The worlds could not be read.",
    );
    expect(screen.queryByText(/boom/)).toBeNull();
  });

  test("asks again on Try again", async () => {
    const onRetry = vi.fn();
    const { user } = renderWith(
      <ErrorState error={LOCKED} onRetry={onRetry}>
        The worlds could not be read.
      </ErrorState>,
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(onRetry).toHaveBeenCalledOnce();
  });

  test("holds Try again back until the moment it was told to wait for", () => {
    renderWith(
      <ErrorState
        error={LOCKED}
        retryAt={Date.now() + 30 * 60_000}
        onRetry={() => undefined}
      >
        The worlds could not be read.
      </ErrorState>,
    );

    const button = screen.getByRole<HTMLButtonElement>("button");
    expect(button.textContent).toBe("Try again in 30 min");
    expect(button.disabled).toBe(true);
  });
});

describe("EmptyState", () => {
  test("is one line when it has neither a title nor an action", () => {
    renderWith(<EmptyState>Nothing matches.</EmptyState>);

    expect(screen.getByText("Nothing matches.")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  test("shows its title with the text and its action", () => {
    renderWith(
      <EmptyState
        title="No worlds yet"
        action={<button type="button">Open folder</button>}
      >
        Play once and the world shows up here.
      </EmptyState>,
    );

    expect(screen.getByText("No worlds yet")).toBeTruthy();
    expect(
      screen.getByText("Play once and the world shows up here."),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Open folder" })).toBeTruthy();
  });
});

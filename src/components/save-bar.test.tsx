import { screen, within } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { SaveBar, type SaveBarDraft } from "@/components/save-bar";
import { renderWith } from "@/test/render";

const CHANGED = "You have unsaved changes";

function draftWith(change: Partial<SaveBarDraft> = {}): SaveBarDraft {
  return {
    changed: true,
    saving: false,
    flashes: 0,
    refusal: null,
    revert: () => undefined,
    save: () => undefined,
    ...change,
  };
}

function bar(draft: SaveBarDraft) {
  return <SaveBar draft={draft} fade="from-background" />;
}

function status(): HTMLElement {
  return screen.getByRole("status", { hidden: true });
}

afterEach(() => {
  Reflect.deleteProperty(Element.prototype, "animate");
});

describe("SaveBar", () => {
  test("stays out of reach while nothing is changed", () => {
    renderWith(bar(draftWith({ changed: false })));

    expect(status().hasAttribute("inert")).toBe(true);
  });

  test("says there are unsaved changes and reverts or saves them", async () => {
    const revert = vi.fn();
    const save = vi.fn();
    const { user } = renderWith(bar(draftWith({ revert, save })));

    expect(status().hasAttribute("inert")).toBe(false);
    expect(within(status()).getByText(CHANGED)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Revert" }));
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(revert).toHaveBeenCalledOnce();
    expect(save).toHaveBeenCalledOnce();
  });

  test("says why a save was refused in place of its own words", () => {
    renderWith(
      bar(draftWith({ refusal: { message: "The width is not a number." } })),
    );

    expect(
      within(status()).getByText("The width is not a number."),
    ).toBeTruthy();
    expect(within(status()).queryByText(CHANGED)).toBeNull();
  });

  test("stays in reach while a save is under way, although nothing is changed any more", () => {
    renderWith(bar(draftWith({ changed: false, saving: true })));

    expect(status().hasAttribute("inert")).toBe(false);
  });

  test("keeps the refusal it showed while it goes away", () => {
    const refused = draftWith({ refusal: { message: "No such Java." } });
    const { rerender } = renderWith(bar(refused));

    rerender(bar(draftWith({ changed: false })));

    expect(status().hasAttribute("inert")).toBe(true);
    expect(within(status()).getByText("No such Java.")).toBeTruthy();
  });

  test("flashes each time the draft asks for attention, not at the start", () => {
    const animate = vi.fn();
    Element.prototype.animate = animate;
    const { rerender } = renderWith(bar(draftWith()));
    expect(animate).not.toHaveBeenCalled();

    rerender(bar(draftWith({ flashes: 1 })));
    rerender(bar(draftWith({ flashes: 1 })));
    expect(animate).toHaveBeenCalledTimes(1);

    rerender(bar(draftWith({ flashes: 2 })));
    expect(animate).toHaveBeenCalledTimes(2);
  });
});

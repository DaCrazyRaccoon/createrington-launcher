import { act, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { Hint } from "@/components/ui/hint";
import { followKeyboardFocus } from "@/lib/keyboard-focus";
import { renderWith } from "@/test/render";

let stop: () => void;

beforeEach(() => {
  stop = followKeyboardFocus();
});

afterEach(() => {
  stop();
});

function hinted() {
  return renderWith(
    <Hint text="Refresh" side="top">
      <button type="button">Again</button>
    </Hint>,
  );
}

test("focus that arrives by Tab opens the hint", async () => {
  const { user } = hinted();

  await user.tab();

  expect((await screen.findByRole("tooltip")).textContent).toBe("Refresh");
});

test("focus that arrives without the keyboard keeps the hint closed", () => {
  hinted();

  act(() => screen.getByRole("button", { name: "Again" }).focus());

  expect(screen.queryByRole("tooltip")).toBeNull();
});

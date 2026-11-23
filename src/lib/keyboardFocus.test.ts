import { afterEach, beforeEach, expect, test } from "vitest";
import { followKeyboardFocus, isFocusByKeyboard } from "@/lib/keyboardFocus";

let stop: () => void;

beforeEach(() => {
  stop = followKeyboardFocus();
});

afterEach(() => {
  stop();
});

function press(key: string, modifiers: KeyboardEventInit = {}) {
  document.body.dispatchEvent(
    new KeyboardEvent("keydown", { key, bubbles: true, ...modifiers }),
  );
}

function point() {
  document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
}

test("focus is not by keyboard before a key was pressed", () => {
  expect(isFocusByKeyboard()).toBe(false);
});

test.each(["Tab", "ArrowDown", "ArrowLeft"])(
  "%s moves focus by keyboard",
  (key) => {
    press(key);

    expect(isFocusByKeyboard()).toBe(true);
  },
);

test.each(["Enter", "a", " ", "Escape"])("%j does not", (key) => {
  press(key);

  expect(isFocusByKeyboard()).toBe(false);
});

test.each([{ altKey: true }, { ctrlKey: true }, { metaKey: true }])(
  "Tab with %j switches a window or a tab and does not count",
  (modifiers) => {
    press("Tab", modifiers);

    expect(isFocusByKeyboard()).toBe(false);
  },
);

test("Shift with Tab counts", () => {
  press("Tab", { shiftKey: true });

  expect(isFocusByKeyboard()).toBe(true);
});

test("the pointer takes focus back", () => {
  press("Tab");
  point();

  expect(isFocusByKeyboard()).toBe(false);
});

test("the root carries the mark the styles read", () => {
  press("Tab");

  expect(document.documentElement.hasAttribute("data-keyboard")).toBe(true);
});

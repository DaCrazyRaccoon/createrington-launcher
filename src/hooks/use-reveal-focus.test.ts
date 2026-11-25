import { createElement } from "react";
import { act, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { renderWith } from "@/test/render";
import { useRevealFocus } from "./use-reveal-focus";

function Probe({ shown }: { shown: boolean }) {
  const [field, reveal] = useRevealFocus(shown);
  return createElement(
    "div",
    null,
    createElement(
      "button",
      { type: "button", onClick: () => reveal(true) },
      "Custom",
    ),
    shown
      ? createElement("input", {
          ref: field,
          "aria-label": "Arguments",
          defaultValue: "-Xss4m",
        })
      : null,
  );
}

function aFrame() {
  return act(() => new Promise((done) => requestAnimationFrame(done)));
}

function field() {
  return screen.getByRole<HTMLInputElement>("textbox", { name: "Arguments" });
}

test("focuses the field with the caret at its end when a reveal shows it", async () => {
  const { user, rerender } = renderWith(createElement(Probe, { shown: false }));

  await user.click(screen.getByRole("button", { name: "Custom" }));
  rerender(createElement(Probe, { shown: true }));

  await waitFor(() => expect(document.activeElement).toBe(field()));
  expect(field().selectionStart).toBe(6);
  expect(field().selectionEnd).toBe(6);
});

test("leaves the focus alone when the field is shown without a reveal", async () => {
  renderWith(createElement(Probe, { shown: true }));

  await aFrame();

  expect(document.activeElement).not.toBe(field());
});

test("one reveal focuses the field once", async () => {
  const { user, rerender } = renderWith(createElement(Probe, { shown: false }));
  await user.click(screen.getByRole("button", { name: "Custom" }));
  rerender(createElement(Probe, { shown: true }));
  await waitFor(() => expect(document.activeElement).toBe(field()));

  rerender(createElement(Probe, { shown: false }));
  rerender(createElement(Probe, { shown: true }));
  await aFrame();

  expect(document.activeElement).not.toBe(field());
});

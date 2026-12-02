import { createElement } from "react";
import { createPortal } from "react-dom";
import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { renderWith } from "@/test/render";
import { rowOpening } from "./row-opening";

function Row({ onOpen }: { onOpen: () => void }) {
  return createElement(
    "div",
    { role: "row", tabIndex: 0, "aria-label": "Sodium", ...rowOpening(onOpen) },
    createElement("span", null, "Sodium"),
    createElement("button", { type: "button" }, "Install"),
    createElement("a", { href: "#page" }, "Page"),
    createElement("input", { "aria-label": "Note" }),
    createElement(
      "select",
      { "aria-label": "Version" },
      createElement("option", null, "1.0"),
    ),
    createElement("textarea", { "aria-label": "Words" }),
    createElement("span", { role: "menuitem" }, "Remove"),
    createElement("span", {
      role: "checkbox",
      "aria-checked": false,
      "aria-label": "Pick",
    }),
    createElement(
      "span",
      { "data-row-action": "" },
      createElement("span", null, "Inside an action"),
    ),
    createPortal(
      createElement("div", null, createElement("span", null, "In a dialog")),
      document.body,
    ),
  );
}

function rowWith(onOpen: () => void) {
  const rendered = renderWith(createElement(Row, { onOpen }));
  return { ...rendered, row: screen.getByRole("row", { name: "Sodium" }) };
}

const CONTROLS: [string, () => HTMLElement][] = [
  ["a button", () => screen.getByRole("button", { name: "Install" })],
  ["a link", () => screen.getByRole("link", { name: "Page" })],
  ["an input", () => screen.getByRole("textbox", { name: "Note" })],
  ["a select", () => screen.getByRole("combobox", { name: "Version" })],
  ["a text area", () => screen.getByRole("textbox", { name: "Words" })],
  ["a menu item", () => screen.getByRole("menuitem", { name: "Remove" })],
  ["a checkbox", () => screen.getByRole("checkbox", { name: "Pick" })],
  ["what a row action holds", () => screen.getByText("Inside an action")],
];

describe("rowOpening, the click", () => {
  test("a click on the row's own text opens it", async () => {
    const onOpen = vi.fn();
    const { user } = rowWith(onOpen);

    await user.click(screen.getByText("Sodium"));

    expect(onOpen).toHaveBeenCalledOnce();
  });

  test.each(CONTROLS)(
    "a click on %s leaves the row closed",
    async (_, control) => {
      const onOpen = vi.fn();
      const { user } = rowWith(onOpen);

      await user.click(control());

      expect(onOpen).not.toHaveBeenCalled();
    },
  );

  test("a click in a dialog the row opened, drawn outside it, leaves the row closed", async () => {
    const onOpen = vi.fn();
    const { user } = rowWith(onOpen);

    await user.click(screen.getByText("In a dialog"));

    expect(onOpen).not.toHaveBeenCalled();
  });
});

describe("rowOpening, the keys", () => {
  test("Enter and Space on the row open it and keep the page from scrolling", () => {
    const onOpen = vi.fn();
    const { row } = rowWith(onOpen);

    expect(fireEvent.keyDown(row, { key: "Enter" })).toBe(false);
    expect(fireEvent.keyDown(row, { key: " " })).toBe(false);

    expect(onOpen).toHaveBeenCalledTimes(2);
  });

  test("another key on the row is left alone", () => {
    const onOpen = vi.fn();
    const { row } = rowWith(onOpen);

    expect(fireEvent.keyDown(row, { key: "a" })).toBe(true);
    expect(fireEvent.keyDown(row, { key: "Tab" })).toBe(true);

    expect(onOpen).not.toHaveBeenCalled();
  });

  test("Enter and Space pressed inside a control of the row stay with the control", () => {
    const onOpen = vi.fn();
    rowWith(onOpen);
    const note = screen.getByRole("textbox", { name: "Note" });

    expect(fireEvent.keyDown(note, { key: "Enter" })).toBe(true);
    expect(fireEvent.keyDown(note, { key: " " })).toBe(true);

    expect(onOpen).not.toHaveBeenCalled();
  });
});

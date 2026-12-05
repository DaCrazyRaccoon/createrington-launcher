import { afterEach, describe, expect, test } from "vitest";
import { keepOpenOnTitleBar } from "./title-bar";

function pressOn(target: EventTarget): boolean {
  const pressed = new Event("pointerdown", { bubbles: true, cancelable: true });
  document.addEventListener("pointerdown", keepOpenOnTitleBar);
  target.dispatchEvent(pressed);
  document.removeEventListener("pointerdown", keepOpenOnTitleBar);
  return pressed.defaultPrevented;
}

function place(html: string): void {
  document.body.innerHTML = html;
}

afterEach(() => {
  document.body.innerHTML = "";
});

describe("keepOpenOnTitleBar", () => {
  test("holds a press on the title bar back, so what is open stays open", () => {
    place(`<header data-title-bar><button id="bar">Minimise</button></header>`);

    expect(pressOn(document.querySelector("#bar")!)).toBe(true);
    expect(pressOn(document.querySelector("header")!)).toBe(true);
  });

  test("lets a press anywhere else through", () => {
    place(`<header data-title-bar></header><main><p id="page">Page</p></main>`);

    expect(pressOn(document.querySelector("#page")!)).toBe(false);
  });

  test("lets a press through that did not land on an element", () => {
    expect(pressOn(document)).toBe(false);
  });
});

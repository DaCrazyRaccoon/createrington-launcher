import { expect, test } from "vitest";
import { pressesControl, isTypingIn, viewerAction } from "./viewerKeys";

const plain = (key: string) => ({
  key,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
});

test("viewerAction maps the keys of the viewer, upper case too", () => {
  expect(viewerAction(plain("v"))).toBe("pick");
  expect(viewerAction(plain("H"))).toBe("drag");
  expect(viewerAction(plain("1"))).toBe("orbit");
  expect(viewerAction(plain("3"))).toBe("walk");
  expect(viewerAction(plain("c"))).toBe("capture");
  expect(viewerAction(plain("l"))).toBe("lighting");
  expect(viewerAction(plain("r"))).toBe("reset");
  expect(viewerAction(plain("["))).toBe("layer-down");
  expect(viewerAction(plain("]"))).toBe("layer-up");
  expect(viewerAction(plain(" "))).toBe("play");
  expect(viewerAction(plain("q"))).toBeNull();
  expect(viewerAction(plain("x"))).toBeNull();
});

test("viewerAction leaves shortcuts with a modifier to the system", () => {
  expect(viewerAction({ ...plain("c"), ctrlKey: true })).toBeNull();
  expect(viewerAction({ ...plain("r"), metaKey: true })).toBeNull();
  expect(viewerAction({ ...plain("1"), altKey: true })).toBeNull();
});

test("isTypingIn sees inputs, sliders and editable text, not buttons", () => {
  const input = document.createElement("input");
  const slider = document.createElement("span");
  slider.setAttribute("role", "slider");
  const button = document.createElement("button");
  expect(isTypingIn(input)).toBe(true);
  expect(isTypingIn(slider)).toBe(true);
  expect(isTypingIn(button)).toBe(false);
  expect(isTypingIn(null)).toBe(false);
});

test("pressesControl keeps Space for the focused button", () => {
  const button = document.createElement("button");
  const canvas = document.createElement("canvas");
  expect(pressesControl("play", button)).toBe(true);
  expect(pressesControl("play", canvas)).toBe(false);
  expect(pressesControl("reset", button)).toBe(false);
});

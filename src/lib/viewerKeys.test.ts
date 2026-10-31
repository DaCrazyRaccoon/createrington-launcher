import { expect, test } from "vitest";
import { typingIn, viewerAction } from "./viewerKeys";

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
  expect(viewerAction(plain("x"))).toBe("xray");
  expect(viewerAction(plain("r"))).toBe("reset");
  expect(viewerAction(plain("["))).toBe("layer-down");
  expect(viewerAction(plain("]"))).toBe("layer-up");
  expect(viewerAction(plain("q"))).toBeNull();
});

test("viewerAction leaves shortcuts with a modifier to the system", () => {
  expect(viewerAction({ ...plain("c"), ctrlKey: true })).toBeNull();
  expect(viewerAction({ ...plain("r"), metaKey: true })).toBeNull();
  expect(viewerAction({ ...plain("1"), altKey: true })).toBeNull();
});

test("typingIn sees inputs, sliders and editable text, not buttons", () => {
  const input = document.createElement("input");
  const slider = document.createElement("span");
  slider.setAttribute("role", "slider");
  const button = document.createElement("button");
  expect(typingIn(input)).toBe(true);
  expect(typingIn(slider)).toBe(true);
  expect(typingIn(button)).toBe(false);
  expect(typingIn(null)).toBe(false);
});

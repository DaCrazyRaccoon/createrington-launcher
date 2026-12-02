import { i18n } from "@lingui/core";
import { describe, expect, test } from "vitest";
import {
  isTypingIn,
  keyRoute,
  pressesControl,
  VIEWER_KEYS,
  viewerAction,
  viewerKeyRows,
  type KeyEvent,
  type KeyScene,
  type ViewerAction,
} from "./viewer-keys";

const plain = (key: string) => ({
  key,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
});

const CODES: Record<string, string> = {
  " ": "Space",
  w: "KeyW",
  l: "KeyL",
  Escape: "Escape",
  Shift: "ShiftLeft",
  Control: "ControlLeft",
};

function pressed(key: string, over: Partial<KeyEvent> = {}): KeyEvent {
  return {
    ...plain(key),
    type: "keydown",
    code: CODES[key] ?? key,
    target: document.body,
    defaultPrevented: false,
    ...over,
  };
}

const SCREENSHOTS: KeyScene = {
  locked: false,
  letGoJustNow: false,
  layered: false,
  acts: false,
  previous: true,
  next: true,
};
const SCHEMATIC: KeyScene = { ...SCREENSHOTS, acts: true };
const FLYING: KeyScene = { ...SCHEMATIC, locked: true };

function element(tag: string, role?: string): HTMLElement {
  const made = document.createElement(tag);
  if (role) made.setAttribute("role", role);
  return made;
}

test("viewerAction maps the keys of the viewer, upper case too", () => {
  expect(viewerAction(plain("v"))).toBe("pick");
  expect(viewerAction(plain("H"))).toBe("drag");
  expect(viewerAction(plain("1"))).toBe("orbit");
  expect(viewerAction(plain("2"))).toBe("flight");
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

test("every action has a key of its own, a label and a way to show the key", () => {
  const actions = Object.keys(VIEWER_KEYS) as ViewerAction[];
  expect(new Set(actions.map((action) => VIEWER_KEYS[action].key)).size).toBe(
    actions.length,
  );
  for (const action of actions) {
    const { key, shown } = VIEWER_KEYS[action];
    const label = i18n._(VIEWER_KEYS[action].label);
    expect(viewerAction(plain(key))).toBe(action);
    expect(label).not.toBe("");
    expect(shown).not.toBe("");
    expect(shown.trim()).toBe(shown);
  }
});

test("the help lists every action once, with the keys the table binds", () => {
  expect(viewerKeyRows()).toEqual([
    { what: "Play or pause", keys: "Space" },
    { what: "Layer down or up", keys: "[ ]" },
    { what: "Orbit, Fly, Walk", keys: "1 2 3" },
    { what: "Drag, Select", keys: "H V" },
    { what: "Lighting", keys: "L" },
    { what: "Capture", keys: "C" },
    { what: "Reset", keys: "R" },
  ]);
  const shown = viewerKeyRows().flatMap((row) => row.keys.split(" "));
  expect(shown.sort()).toEqual(
    Object.values(VIEWER_KEYS)
      .map((key) => key.shown)
      .sort(),
  );
});

test("isTypingIn sees inputs, sliders and editable text, not buttons", () => {
  expect(isTypingIn(element("input"))).toBe(true);
  expect(isTypingIn(element("span", "slider"))).toBe(true);
  expect(isTypingIn(element("button"))).toBe(false);
  expect(isTypingIn(null)).toBe(false);
});

test("pressesControl keeps Space for the focused button", () => {
  expect(pressesControl("play", element("button"))).toBe(true);
  expect(pressesControl("play", element("canvas"))).toBe(false);
  expect(pressesControl("reset", element("button"))).toBe(false);
});

describe("keyRoute, a viewer without a canvas", () => {
  test("Esc closes, the arrows step, Tab stays inside", () => {
    expect(keyRoute(pressed("Escape"), SCREENSHOTS)).toEqual({ to: "close" });
    expect(keyRoute(pressed("ArrowLeft"), SCREENSHOTS)).toEqual({
      to: "previous",
    });
    expect(keyRoute(pressed("ArrowRight"), SCREENSHOTS)).toEqual({
      to: "next",
    });
    expect(keyRoute(pressed("Tab"), SCREENSHOTS)).toEqual({ to: "tab" });
  });

  test("an arrow does nothing at the end of the list", () => {
    const first = { ...SCREENSHOTS, previous: false };
    const last = { ...SCREENSHOTS, next: false };
    expect(keyRoute(pressed("ArrowLeft"), first)).toEqual({ to: "nothing" });
    expect(keyRoute(pressed("ArrowRight"), first)).toEqual({ to: "next" });
    expect(keyRoute(pressed("ArrowRight"), last)).toEqual({ to: "nothing" });
  });

  test("the keys of the canvas mean nothing", () => {
    expect(keyRoute(pressed("l"), SCREENSHOTS)).toEqual({ to: "nothing" });
    expect(keyRoute(pressed(" "), SCREENSHOTS)).toEqual({ to: "nothing" });
  });

  test("a key something else already took is left alone", () => {
    const taken = { defaultPrevented: true };
    expect(keyRoute(pressed("Escape", taken), SCREENSHOTS)).toEqual({
      to: "nothing",
    });
    expect(keyRoute(pressed("Tab", taken), SCREENSHOTS)).toEqual({
      to: "nothing",
    });
  });

  test("letting a key go does nothing", () => {
    expect(keyRoute(pressed("Escape", { type: "keyup" }), SCREENSHOTS)).toEqual(
      { to: "nothing" },
    );
  });
});

describe("keyRoute, the schematic viewer", () => {
  test("a key of the table runs its action", () => {
    expect(keyRoute(pressed("l"), SCHEMATIC)).toEqual({
      to: "action",
      action: "lighting",
    });
    expect(keyRoute(pressed(" "), SCHEMATIC)).toEqual({
      to: "action",
      action: "play",
    });
  });

  test("an action runs even when something else took the key", () => {
    expect(
      keyRoute(pressed("l", { defaultPrevented: true }), SCHEMATIC),
    ).toEqual({ to: "action", action: "lighting" });
  });

  test("Space is left to the button that has the focus", () => {
    const onButton = { target: element("button") };
    expect(keyRoute(pressed(" ", onButton), SCHEMATIC)).toEqual({
      to: "nothing",
    });
    expect(keyRoute(pressed("l", onButton), SCHEMATIC)).toEqual({
      to: "action",
      action: "lighting",
    });
  });

  test("the slider keeps its arrows and letters, Esc and Tab still work on it", () => {
    const onSlider = { target: element("span", "slider") };
    expect(keyRoute(pressed("l", onSlider), SCHEMATIC)).toEqual({
      to: "nothing",
    });
    expect(keyRoute(pressed("ArrowLeft", onSlider), SCHEMATIC)).toEqual({
      to: "nothing",
    });
    expect(keyRoute(pressed("Escape", onSlider), SCHEMATIC)).toEqual({
      to: "close",
    });
  });

  test("a dialog over the viewer takes every key", () => {
    const layered = { ...SCHEMATIC, layered: true };
    for (const key of ["l", " ", "Escape", "ArrowLeft", "Tab"]) {
      expect(keyRoute(pressed(key), layered)).toEqual({ to: "nothing" });
    }
  });

  test("Esc, the arrows and Tab work as in any viewer", () => {
    expect(keyRoute(pressed("Escape"), SCHEMATIC)).toEqual({ to: "close" });
    expect(keyRoute(pressed("ArrowLeft"), SCHEMATIC)).toEqual({
      to: "previous",
    });
    expect(keyRoute(pressed("Tab"), SCHEMATIC)).toEqual({ to: "tab" });
  });
});

describe("keyRoute, while the canvas holds the pointer", () => {
  test("the movement keys move, pressed and let go", () => {
    for (const key of ["w", " ", "Shift", "Control"]) {
      expect(keyRoute(pressed(key), FLYING)).toEqual({ to: "move" });
      expect(keyRoute(pressed(key, { type: "keyup" }), FLYING)).toEqual({
        to: "move",
      });
    }
  });

  test("Esc lets the pointer go and closes nothing", () => {
    expect(keyRoute(pressed("Escape"), FLYING)).toEqual({ to: "let-go" });
    expect(keyRoute(pressed("Escape", { type: "keyup" }), FLYING)).toEqual({
      to: "nothing",
    });
  });

  test("no other key does anything, under a dialog the movement keys still move", () => {
    expect(keyRoute(pressed("l"), FLYING)).toEqual({ to: "nothing" });
    expect(keyRoute(pressed("ArrowLeft"), FLYING)).toEqual({ to: "nothing" });
    expect(keyRoute(pressed("Tab"), FLYING)).toEqual({ to: "nothing" });
    expect(keyRoute(pressed("w"), { ...FLYING, layered: true })).toEqual({
      to: "move",
    });
  });

  test("the Esc that follows the browser letting go does not close the viewer", () => {
    const justLetGo = { ...SCHEMATIC, letGoJustNow: true };
    expect(keyRoute(pressed("Escape"), justLetGo)).toEqual({ to: "nothing" });
    expect(keyRoute(pressed("l"), justLetGo)).toEqual({
      to: "action",
      action: "lighting",
    });
    expect(keyRoute(pressed("Escape"), SCHEMATIC)).toEqual({ to: "close" });
  });
});

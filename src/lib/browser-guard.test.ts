import { afterEach, describe, expect, it } from "vitest";
import {
  guardAgainstBrowser,
  isBrowserKey,
  keepsNativeMenu,
  type BrowserKeyPress,
} from "./browser-guard";

function press(
  key: string,
  held: Partial<BrowserKeyPress> = {},
): BrowserKeyPress {
  return {
    key,
    code: /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : key,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
    altKey: false,
    ...held,
  };
}

describe("isBrowserKey", () => {
  it("takes the keys that reload, print, find, save or open dev tools", () => {
    expect(isBrowserKey(press("F5"))).toBe(true);
    expect(isBrowserKey(press("F5", { ctrlKey: true }))).toBe(true);
    expect(isBrowserKey(press("r", { ctrlKey: true }))).toBe(true);
    expect(isBrowserKey(press("R", { ctrlKey: true, shiftKey: true }))).toBe(
      true,
    );
    expect(isBrowserKey(press("p", { ctrlKey: true }))).toBe(true);
    expect(isBrowserKey(press("s", { metaKey: true }))).toBe(true);
    expect(isBrowserKey(press("f", { ctrlKey: true }))).toBe(true);
    expect(isBrowserKey(press("F3"))).toBe(true);
    expect(isBrowserKey(press("F7"))).toBe(true);
    expect(isBrowserKey(press("F12"))).toBe(true);
    expect(isBrowserKey(press("I", { ctrlKey: true, shiftKey: true }))).toBe(
      true,
    );
  });

  it("leaves editing keys and the app's own keys alone", () => {
    expect(isBrowserKey(press("c", { ctrlKey: true }))).toBe(false);
    expect(isBrowserKey(press("v", { ctrlKey: true }))).toBe(false);
    expect(isBrowserKey(press("x", { ctrlKey: true }))).toBe(false);
    expect(isBrowserKey(press("a", { ctrlKey: true }))).toBe(false);
    expect(isBrowserKey(press("z", { ctrlKey: true }))).toBe(false);
    expect(isBrowserKey(press("r"))).toBe(false);
    expect(isBrowserKey(press("Escape"))).toBe(false);
    expect(isBrowserKey(press("ArrowLeft"))).toBe(false);
    expect(isBrowserKey(press("r", { ctrlKey: true, altKey: true }))).toBe(
      false,
    );
  });

  it("takes the same keys on a keyboard layout without Latin letters", () => {
    const russian = (key: string, code: string, shiftKey = false) =>
      press(key, { code, ctrlKey: true, shiftKey });

    expect(isBrowserKey(russian("к", "KeyR"))).toBe(true);
    expect(isBrowserKey(russian("з", "KeyP"))).toBe(true);
    expect(isBrowserKey(russian("а", "KeyF"))).toBe(true);
    expect(isBrowserKey(russian("Ш", "KeyI", true))).toBe(true);
    expect(isBrowserKey(russian("с", "KeyC"))).toBe(false);
    expect(isBrowserKey(russian("м", "KeyV"))).toBe(false);
  });
});

describe("keepsNativeMenu", () => {
  it("keeps the native menu in text fields only", () => {
    const text = document.createElement("input");
    const search = document.createElement("input");
    search.type = "search";
    const box = document.createElement("input");
    box.type = "checkbox";
    const area = document.createElement("textarea");
    const button = document.createElement("button");

    expect(keepsNativeMenu(text)).toBe(true);
    expect(keepsNativeMenu(search)).toBe(true);
    expect(keepsNativeMenu(area)).toBe(true);
    expect(keepsNativeMenu(box)).toBe(false);
    expect(keepsNativeMenu(button)).toBe(false);
    expect(keepsNativeMenu(null)).toBe(false);
  });
});

describe("guardAgainstBrowser", () => {
  let stop: (() => void) | null = null;
  let listening: ((event: KeyboardEvent) => void) | null = null;

  afterEach(() => {
    stop?.();
    stop = null;
    if (listening) document.removeEventListener("keydown", listening);
    listening = null;
    document.body.replaceChildren();
  });

  function contextMenuOn(target: Element) {
    const event = new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
    });
    target.dispatchEvent(event);
    return event;
  }

  it("stops the browser menu outside text fields and keeps it inside", () => {
    stop = guardAgainstBrowser();
    const panel = document.createElement("div");
    const field = document.createElement("input");
    document.body.append(panel, field);

    expect(contextMenuOn(panel).defaultPrevented).toBe(true);
    expect(contextMenuOn(field).defaultPrevented).toBe(false);
  });

  it("stops browser keys without keeping them from the app", () => {
    stop = guardAgainstBrowser();
    const seen: string[] = [];
    listening = (event) => seen.push(event.key);
    document.addEventListener("keydown", listening);
    const reload = new KeyboardEvent("keydown", {
      key: "F5",
      bubbles: true,
      cancelable: true,
    });
    const copy = new KeyboardEvent("keydown", {
      key: "c",
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });

    document.body.dispatchEvent(reload);
    document.body.dispatchEvent(copy);

    expect(reload.defaultPrevented).toBe(true);
    expect(copy.defaultPrevented).toBe(false);
    expect(seen).toEqual(["F5", "c"]);
  });

  it("lets go again once stopped", () => {
    guardAgainstBrowser()();
    const panel = document.createElement("div");
    document.body.append(panel);

    expect(contextMenuOn(panel).defaultPrevented).toBe(false);
  });
});

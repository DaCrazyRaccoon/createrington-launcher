import { setupI18n } from "@lingui/core";
import { afterEach, expect, test, vi } from "vitest";
import { linkedPair, type FromProbe } from "../link";
import { startProbe } from "./probe";

let stop: (() => void) | null = null;

function last<T>(all: readonly T[]): T | undefined {
  return all[all.length - 1];
}

function start() {
  const i18n = setupI18n({
    locale: "en",
    messages: { en: { saves: "Saves", hours: "{n} hours played" } },
  });
  const links = linkedPair();
  const heard: FromProbe[] = [];
  links.window.listen((message) => heard.push(message));
  const onLanguage = vi.fn();
  const onLeave = vi.fn();
  stop = startProbe({
    i18n,
    link: links.probe,
    language: "sk",
    onLanguage,
    onLeave,
  });
  const screens = () =>
    heard.flatMap((message) =>
      message.type === "screen"
        ? [message.texts.map((text) => text.id).join(",")]
        : [],
    );
  return { i18n, links, heard, screens, onLanguage, onLeave };
}

afterEach(() => {
  stop?.();
  stop = null;
  document.body.innerHTML = "";
});

test("tells the window what the screen shows and follows it", async () => {
  const { i18n, heard, screens } = start();
  expect(heard[0]).toEqual({ type: "ready", language: "sk" });

  document.body.innerHTML = `<h1>${i18n._("saves")}</h1>`;
  await vi.waitFor(() => expect(last(screens())).toBe("saves"));

  const line = document.createElement("p");
  line.textContent = i18n._("hours", { n: 12 });
  document.body.append(line);
  await vi.waitFor(() => expect(last(screens())).toBe("saves,hours"));

  const latest = last(heard);
  expect(latest?.type === "screen" && latest.texts[1].values).toEqual([
    { n: 12 },
  ]);
});

test("answers a window that opens later", async () => {
  const { i18n, links, heard, screens } = start();
  document.body.innerHTML = `<h1>${i18n._("saves")}</h1>`;
  await vi.waitFor(() => expect(screens()).toHaveLength(1));

  links.window.send({ type: "here" });

  expect(heard.filter((message) => message.type === "ready")).toHaveLength(2);
  expect(screens()).toEqual(["saves", "saves"]);
});

test("rings the selected text and lets go of it", async () => {
  const { i18n, links, screens } = start();
  document.body.innerHTML = `<h1>${i18n._("saves")}</h1><p>Createrington</p>`;
  await vi.waitFor(() => expect(screens()).toHaveLength(1));

  links.window.send({ type: "select", id: "saves" });
  expect(document.querySelector("[data-translate-ring]")?.tagName).toBe("H1");

  links.window.send({ type: "select", id: null });
  expect(document.querySelector("[data-translate-ring]")).toBeNull();
});

test("Alt and a click pick a text without pressing what it is on", async () => {
  const { i18n, heard, screens } = start();
  document.body.innerHTML = `<button><span>${i18n._("saves")}</span></button>`;
  await vi.waitFor(() => expect(screens()).toHaveLength(1));
  const button = document.querySelector("button") as HTMLButtonElement;
  const pressed = vi.fn();
  button.addEventListener("click", pressed);
  const text = button.firstElementChild as HTMLElement;

  text.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
  expect(last(heard)).toEqual({ type: "picked", id: "saves" });
  expect(pressed).not.toHaveBeenCalled();
  expect(text.hasAttribute("data-translate-ring")).toBe(true);

  text.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  expect(pressed).toHaveBeenCalledOnce();
});

test("Alt and a click on a text nobody knows press nothing and pick nothing", async () => {
  const { i18n, heard, screens } = start();
  document.body.innerHTML = `<section aria-label="${i18n._("saves")}"><button>Createrington</button></section>`;
  await vi.waitFor(() => expect(screens()).toHaveLength(1));
  const button = document.querySelector("button") as HTMLButtonElement;
  const pressed = vi.fn();
  button.addEventListener("click", pressed);
  const before = heard.length;

  for (const type of ["pointerdown", "mousedown", "click"]) {
    button.dispatchEvent(new MouseEvent(type, { bubbles: true, altKey: true }));
  }

  expect(pressed).not.toHaveBeenCalled();
  expect(heard).toHaveLength(before);
  expect(document.querySelector("[data-translate-ring]")).toBeNull();
});

test("Alt and a click pick a button that has only a label", async () => {
  const { i18n, heard, screens } = start();
  document.body.innerHTML = `<button aria-label="${i18n._("saves")}"><svg></svg></button>`;
  await vi.waitFor(() => expect(screens()).toHaveLength(1));
  const icon = document.querySelector("svg") as SVGElement;

  icon.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));

  expect(last(heard)).toEqual({ type: "picked", id: "saves" });
});

test("keeps the Alt key from the window while it runs, and only then", () => {
  const press = () => {
    const event = new KeyboardEvent("keyup", {
      key: "Alt",
      bubbles: true,
      cancelable: true,
    });
    document.body.dispatchEvent(event);
    return event.defaultPrevented;
  };
  start();
  expect(press()).toBe(true);

  stop?.();
  stop = null;
  expect(press()).toBe(false);
});

test("hands a new language and the end to the launcher", () => {
  const { links, onLanguage, onLeave } = start();

  links.window.send({ type: "language", code: "sk" });
  expect(onLanguage).not.toHaveBeenCalled();
  links.window.send({ type: "language", code: "cs" });
  expect(onLanguage).toHaveBeenCalledWith("cs");
  links.window.send({ type: "bye" });
  expect(onLeave).toHaveBeenCalledOnce();
});

test("stops recording and takes its ring away when it stops", async () => {
  const { i18n, links, heard, screens } = start();
  document.body.innerHTML = `<h1>${i18n._("saves")}</h1>`;
  await vi.waitFor(() => expect(screens()).toHaveLength(1));
  links.window.send({ type: "select", id: "saves" });

  stop?.();
  stop = null;
  const before = heard.length;
  document.body.innerHTML = `<h2>${i18n._("saves")}</h2>`;
  await new Promise((done) => setTimeout(done, 150));

  expect(document.querySelector("[data-translate-ring]")).toBeNull();
  expect(heard).toHaveLength(before);
});

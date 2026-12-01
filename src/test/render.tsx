import type { ReactElement } from "react";
import { cleanup, configure, render, renderHook } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach } from "vitest";
import { mockBackend, resetBackend, type Commands } from "./backend";
import { InEnglish } from "./in-english";

const WAIT_MS = 5_000;

class StillObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

globalThis.ResizeObserver ??= StillObserver;
Element.prototype.scrollTo ??= () => undefined;
Element.prototype.scrollIntoView ??= () => undefined;
Element.prototype.setPointerCapture ??= () => undefined;
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.releasePointerCapture ??= () => undefined;

configure({ asyncUtilTimeout: WAIT_MS });

afterEach(async () => {
  cleanup();
  await Promise.resolve();
  const unanswered = resetBackend();
  if (unanswered.length > 0) {
    throw new Error(
      `The test left commands without an answer: ${[...new Set(unanswered)].join(", ")}`,
    );
  }
});

export function renderWith(ui: ReactElement, commands: Commands = {}) {
  const backend = mockBackend(commands);
  const user = userEvent.setup({ delay: null });
  return { ...render(ui, { wrapper: InEnglish }), backend, user };
}

export function renderHookWith<Result>(
  hook: () => Result,
  commands: Commands = {},
) {
  const backend = mockBackend(commands);
  return { ...renderHook(hook, { wrapper: InEnglish }), backend };
}

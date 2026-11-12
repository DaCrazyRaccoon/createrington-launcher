import type { ReactElement } from "react";
import { cleanup, render, renderHook } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach } from "vitest";
import { mockBackend, resetBackend, type Commands } from "./backend";

class StillObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

globalThis.ResizeObserver ??= StillObserver;
Element.prototype.scrollTo ??= () => undefined;

afterEach(() => {
  cleanup();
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
  return { ...render(ui), backend, user };
}

export function renderHookWith<Result>(
  hook: () => Result,
  commands: Commands = {},
) {
  const backend = mockBackend(commands);
  return { ...renderHook(hook), backend };
}

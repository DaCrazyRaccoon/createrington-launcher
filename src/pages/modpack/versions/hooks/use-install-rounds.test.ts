import { expect, test } from "vitest";
import { renderHookWith } from "@/test/render";
import { useInstallRounds, type InstallState } from "./use-install-rounds";

const IDLE: InstallState = {
  installed: "1.7.0",
  latest: "1.8.0",
  busy: false,
  playing: false,
};

function renderRounds() {
  const given = { action: IDLE };
  const rendered = renderHookWith(() => useInstallRounds(given.action));
  return {
    rounds: () => rendered.result.current,
    become(action: Partial<InstallState>) {
      given.action = { ...given.action, ...action };
      rendered.rerender();
    },
  };
}

test("counts one round when an install ends, whatever it changed on the way", () => {
  const { rounds, become } = renderRounds();

  become({ busy: true });
  become({ installed: "1.8.0" });
  expect(rounds()).toBe(0);

  become({ busy: false });
  expect(rounds()).toBe(1);
});

test("counts a round when the installed or the newest version changes at rest", () => {
  const { rounds, become } = renderRounds();

  become({ latest: "1.9.0" });
  expect(rounds()).toBe(1);

  become({ installed: null });
  expect(rounds()).toBe(2);

  become({ installed: null });
  expect(rounds()).toBe(2);
});

test("counts nothing for a game that starts and stops", () => {
  const { rounds, become } = renderRounds();

  become({ busy: true, playing: true });
  become({ busy: false, playing: false });

  expect(rounds()).toBe(0);
});

test("counts the install that ran before the game once the game has started", () => {
  const { rounds, become } = renderRounds();

  become({ busy: true });
  become({ busy: true, playing: true, installed: "1.8.0" });

  expect(rounds()).toBe(1);
});

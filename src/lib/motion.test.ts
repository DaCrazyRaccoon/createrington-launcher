import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { reducesMotion } from "./motion";

type MotionModule = typeof import("./motion");

interface FakeSystem {
  matches: boolean;
  addEventListener: (type: string, listener: () => void) => void;
  turn: (reduces: boolean) => void;
}

function systemThat(reduces: boolean): FakeSystem {
  const listeners: (() => void)[] = [];
  const system: FakeSystem = {
    matches: reduces,
    addEventListener: (_, listener) => listeners.push(listener),
    turn(next) {
      system.matches = next;
      listeners.forEach((listener) => listener());
    },
  };
  return system;
}

describe("reducesMotion", () => {
  test("follows the system until the player chooses", () => {
    expect(reducesMotion("system", true)).toBe(true);
    expect(reducesMotion("system", false)).toBe(false);
  });

  test("keeps the player's choice whatever the system asks", () => {
    expect(reducesMotion("on", false)).toBe(true);
    expect(reducesMotion("off", true)).toBe(false);
  });
});

describe("the motion of the window", () => {
  let motion: MotionModule;

  function follow(system: FakeSystem) {
    vi.stubGlobal("window", { matchMedia: () => system });
    motion.followSystemMotion();
  }

  beforeEach(async () => {
    const attributes = new Set<string>();
    vi.stubGlobal("document", {
      documentElement: {
        hasAttribute: (name: string) => attributes.has(name),
        toggleAttribute: (name: string, on: boolean) =>
          on ? attributes.add(name) : attributes.delete(name),
      },
    });
    vi.resetModules();
    motion = await import("./motion");
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  test("moves freely until something asks for less", () => {
    expect(motion.isMotionReduced()).toBe(false);
  });

  test("starts from what the system asks and follows it as it changes", () => {
    const system = systemThat(true);

    follow(system);
    expect(motion.isMotionReduced()).toBe(true);

    system.turn(false);
    expect(motion.isMotionReduced()).toBe(false);
  });

  test("a choice of the player holds whatever the system asks", () => {
    const system = systemThat(false);
    follow(system);

    motion.chooseMotion("on");
    expect(motion.isMotionReduced()).toBe(true);
    system.turn(true);
    system.turn(false);
    expect(motion.isMotionReduced()).toBe(true);

    motion.chooseMotion("off");
    system.turn(true);
    expect(motion.isMotionReduced()).toBe(false);
  });

  test("going back to the system choice takes up what the system asks now", () => {
    const system = systemThat(true);
    follow(system);
    motion.chooseMotion("off");

    motion.chooseMotion("system");

    expect(motion.isMotionReduced()).toBe(true);
  });
});

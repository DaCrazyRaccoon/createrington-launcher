import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

type Frame = typeof import("./frame");

const root = document.documentElement;
let frame: Frame;

beforeEach(async () => {
  vi.resetModules();
  frame = await import("./frame");
});

afterEach(() => {
  delete root.dataset.systemFrame;
});

describe("the window frame", () => {
  test("is the launcher's own until something says otherwise", () => {
    expect(frame.usesSystemFrameNow()).toBe(false);
  });

  test("starts from the frame the window was opened with", () => {
    root.dataset.systemFrame = "true";

    frame.followWindowFrame();

    expect(frame.usesSystemFrameNow()).toBe(true);
  });

  test("marks the launcher's own frame on the page when the window names none", () => {
    frame.followWindowFrame();

    expect(frame.usesSystemFrameNow()).toBe(false);
    expect(root.dataset.systemFrame).toBe("false");
  });

  test("a chosen frame is marked on the page and told to the listeners", () => {
    const told = vi.fn();
    frame.onFrameChange(told);

    frame.chooseFrame(true);

    expect(frame.usesSystemFrameNow()).toBe(true);
    expect(root.dataset.systemFrame).toBe("true");
    expect(told).toHaveBeenCalledTimes(1);

    frame.chooseFrame(false);

    expect(frame.usesSystemFrameNow()).toBe(false);
    expect(root.dataset.systemFrame).toBe("false");
    expect(told).toHaveBeenCalledTimes(2);
  });

  test("choosing the frame it already has tells nobody", () => {
    const told = vi.fn();
    frame.chooseFrame(true);
    frame.onFrameChange(told);

    frame.chooseFrame(true);

    expect(told).not.toHaveBeenCalled();
  });

  test("a listener that let go hears nothing more", () => {
    const told = vi.fn();
    frame.onFrameChange(told)();

    frame.chooseFrame(true);

    expect(told).not.toHaveBeenCalled();
  });
});

import { describe, expect, it } from "vitest";
import {
  hookFailureText,
  hookFailureTitle,
  hooksKey,
  type HookFailure,
} from "./hooks";

const FAILED: HookFailure = {
  hook: "pre-launch",
  problem: "The pre-launch command ended with exit code 1.",
  output: "fatal: not a git repository",
};

describe("hookFailureTitle", () => {
  it("names the command that failed", () => {
    expect(hookFailureTitle(FAILED)).toBe("The pre-launch command failed");
    expect(hookFailureTitle({ ...FAILED, hook: "post-exit" })).toBe(
      "The post-exit command failed",
    );
  });
});

describe("hookFailureText", () => {
  it("says what became of the game after the problem", () => {
    expect(hookFailureText(FAILED)).toBe(
      "The pre-launch command ended with exit code 1. The game was not started.",
    );
    expect(hookFailureText({ ...FAILED, hook: "post-exit" })).toBe(
      "The pre-launch command ended with exit code 1. The game itself ended as usual.",
    );
    expect(hookFailureText({ ...FAILED, hook: "wrapper" })).toBe(
      "The pre-launch command ended with exit code 1.",
    );
  });
});

describe("hooksKey", () => {
  it("changes only with a command in effect", () => {
    const off = {
      preLaunch: "a",
      preLaunchOn: false,
      wrapper: "b",
      wrapperOn: false,
      postExit: "c",
      postExitOn: false,
    };
    expect(hooksKey(off)).toBe(hooksKey({ ...off, preLaunch: "z" }));
    expect(hooksKey(off)).not.toBe(hooksKey({ ...off, preLaunchOn: true }));
    expect(hooksKey({ ...off, wrapperOn: true })).toBe("\nb\n");
  });
});

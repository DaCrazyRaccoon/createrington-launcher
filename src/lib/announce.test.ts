import { describe, expect, it } from "vitest";
import {
  actionShare,
  actionStage,
  announce,
  lastSpoken,
  onSpoken,
  REPEAT_MS,
  shouldSpeak,
  spokenLine,
  updateShare,
  updateStage,
} from "./announce";
import { labelOnly, type InstallProgress } from "./mainAction";

const downloading: InstallProgress = {
  label: "Downloading",
  done: 40,
  total: 100,
  filesDone: 3,
  filesTotal: 10,
};

describe("shouldSpeak", () => {
  const heard = { stage: "Installing, downloading", share: 40, at: 1000 };

  it("speaks the first time and on every new stage", () => {
    expect(shouldSpeak(null, "Installing", null, 0)).toBe(true);
    expect(shouldSpeak(heard, "Installing", 40, 1001)).toBe(true);
  });

  it("speaks a new percent only once the wait has passed", () => {
    expect(shouldSpeak(heard, heard.stage, 55, 1000 + REPEAT_MS - 1)).toBe(
      false,
    );
    expect(shouldSpeak(heard, heard.stage, 55, 1000 + REPEAT_MS)).toBe(true);
  });

  it("stays quiet when the percent has not moved", () => {
    expect(shouldSpeak(heard, heard.stage, 40, 1000 + REPEAT_MS * 3)).toBe(
      false,
    );
  });
});

describe("lines", () => {
  it("name the action, its step and the percent", () => {
    const stage = actionStage("Installing", downloading);
    expect(stage).toBe("Installing, downloading");
    expect(spokenLine(stage, actionShare(downloading))).toBe(
      "Installing, downloading, 40 percent",
    );
  });

  it("do not repeat a step that says the same as the action", () => {
    expect(actionStage("Installing", labelOnly("Installing"))).toBe(
      "Installing",
    );
  });

  it("keep a waiting line whole and leave out a percent that is unknown", () => {
    const waiting = labelOnly("Waiting for another instance to finish");
    expect(actionStage("Updating", waiting)).toBe(
      "Updating, waiting for another instance to finish",
    );
    expect(actionShare(waiting)).toBeNull();
    expect(actionShare({ ...downloading, measuring: true })).toBeNull();
  });

  it("follow a launcher update from download to install", () => {
    expect(updateStage(null)).toBe("Downloading the update");
    expect(updateShare(null)).toBeNull();
    const half = { downloaded: 50, total: 200, whole: false };
    expect(updateStage(half)).toBe("Downloading the update");
    expect(updateShare(half)).toBe(25);
    const whole = { downloaded: 200, total: 200, whole: true };
    expect(updateStage(whole)).toBe("Installing the update");
    expect(updateStage(half, true)).toBe("Downloading the update");
    expect(updateStage(whole, true)).toBe("Saving the update");
    expect(updateShare(whole)).toBeNull();
    const unsized = { downloaded: 200, total: null, whole: true };
    expect(updateStage(unsized)).toBe("Installing the update");
    const unchecked = { downloaded: 200, total: 200, whole: false };
    expect(updateStage(unchecked)).toBe("Downloading the update");
    expect(updateShare(unchecked)).toBe(100);
    expect(
      updateShare({ downloaded: 50, total: null, whole: false }),
    ).toBeNull();
  });
});

describe("announce", () => {
  it("tells every listener and gives the same line a new id", () => {
    const heard: string[] = [];
    const stop = onSpoken(() => heard.push(lastSpoken().text));
    announce("Install finished");
    const first = lastSpoken().id;
    announce("Install finished");
    stop();
    announce("unheard");

    expect(heard).toEqual(["Install finished", "Install finished"]);
    expect(lastSpoken().id).toBe(first + 2);
  });
});

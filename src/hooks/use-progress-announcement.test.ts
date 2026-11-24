import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { lastSpoken } from "@/lib/announce";
import { renderHookWith } from "@/test/render";
import { useProgressAnnouncement } from "./use-progress-announcement";

function listen(stage: string | null, share: number | null = null) {
  const said = { stage, share };
  const { rerender } = renderHookWith(() =>
    useProgressAnnouncement(said.stage, said.share),
  );
  return (nextStage: string | null, nextShare: number | null = null) => {
    said.stage = nextStage;
    said.share = nextShare;
    rerender();
  };
}

describe("useProgressAnnouncement", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 10, 24, 12, 0, 0));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  test("says nothing while nothing is going on", () => {
    const before = lastSpoken().id;

    listen(null);

    expect(lastSpoken().id).toBe(before);
  });

  test("says a stage when it starts, with how far it is", () => {
    listen("Updating", 40);
    expect(lastSpoken().text).toBe("Updating, 40 percent");

    listen("Installing the update");
    expect(lastSpoken().text).toBe("Installing the update");
  });

  test("says how far a stage has come ten seconds after it last spoke, not before", () => {
    const say = listen("Updating", 40);
    const first = lastSpoken().id;

    vi.advanceTimersByTime(9_999);
    say("Updating", 55);
    expect(lastSpoken().id).toBe(first);

    vi.advanceTimersByTime(1);
    say("Updating", 60);
    expect(lastSpoken().text).toBe("Updating, 60 percent");
    expect(lastSpoken().id).toBe(first + 1);
  });

  test("does not repeat a stage that has not moved, however long it takes", () => {
    const say = listen("Updating", 40);
    const first = lastSpoken().id;

    vi.advanceTimersByTime(60_000);
    say("Updating", 40);

    expect(lastSpoken().id).toBe(first);
  });

  test("says a new stage at once", () => {
    const say = listen("Updating", 40);

    say("Updating, installing", 40);

    expect(lastSpoken().text).toBe("Updating, installing, 40 percent");
  });

  test("says a stage again when it starts over after the work ended", () => {
    const say = listen("Updating", 40);
    const first = lastSpoken().id;

    say(null);
    expect(lastSpoken().id).toBe(first);

    say("Updating", 40);
    expect(lastSpoken().id).toBe(first + 1);
  });
});

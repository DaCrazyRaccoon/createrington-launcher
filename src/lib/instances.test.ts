import { beforeEach, describe, expect, test, vi } from "vitest";
import { invokeInTurn, isInTurn, stopWaitingRuns } from "./instances";
import { invoke } from "./invoke";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

interface Asked {
  command: string;
  instance: unknown;
  answer: (value: unknown) => void;
  refuse: (error: unknown) => void;
}

const asked: Asked[] = [];

function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function commands(): string[] {
  return asked.map((call) => call.command);
}

beforeEach(() => {
  asked.length = 0;
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(
    (command: string, args?: Record<string, unknown>) =>
      new Promise((answer, refuse) => {
        asked.push({ command, instance: args?.instance, answer, refuse });
      }),
  );
});

describe("invokeInTurn", () => {
  test("runs the commands of an instance one at a time, in the order asked", async () => {
    const first = invokeInTurn<string>("content_switch", "a", { path: "x" });
    const second = invokeInTurn<string>("install_start", "a");
    const third = invokeInTurn<string>("content_remove", "a");
    await settled();
    expect(commands()).toEqual(["content_switch"]);
    expect(asked[0].instance).toBe("a");

    asked[0].answer("one");
    await expect(first).resolves.toBe("one");
    await settled();
    expect(commands()).toEqual(["content_switch", "install_start"]);

    asked[1].answer("two");
    await expect(second).resolves.toBe("two");
    await settled();
    expect(commands()).toEqual([
      "content_switch",
      "install_start",
      "content_remove",
    ]);

    asked[2].answer("three");
    await expect(third).resolves.toBe("three");
  });

  test("a refused command does not hold up the next one", async () => {
    const first = invokeInTurn("content_switch", "a");
    const second = invokeInTurn<string>("content_switch", "a");
    await settled();

    asked[0].refuse({ kind: "content-missing", message: "gone" });
    await expect(first).rejects.toEqual({
      kind: "content-missing",
      message: "gone",
    });
    await settled();
    expect(asked).toHaveLength(2);

    asked[1].answer("done");
    await expect(second).resolves.toBe("done");
  });

  test("instances do not wait for each other", async () => {
    void invokeInTurn("content_switch", "a");
    void invokeInTurn("content_switch", "b");
    await settled();
    expect(asked.map((call) => call.instance)).toEqual(["a", "b"]);
    asked[0].answer(null);
    asked[1].answer(null);
    await settled();
  });

  test("an instance is in turn until its last command has answered", async () => {
    expect(isInTurn("a")).toBe(false);
    void invokeInTurn("content_update", "a");
    void invokeInTurn("content_switch", "a");
    expect(isInTurn("a")).toBe(true);
    await settled();

    asked[0].answer(null);
    await settled();
    expect(isInTurn("a")).toBe(true);

    asked[1].answer(null);
    await settled();
    expect(isInTurn("a")).toBe(false);
  });

  test("a stop drops the waiting runs that can be stopped and nothing else", async () => {
    const running = invokeInTurn("content_update", "a", undefined, true);
    const waiting = invokeInTurn("content_install", "a", undefined, true);
    const flip = invokeInTurn<string>("content_switch", "a");
    await settled();

    stopWaitingRuns("a");
    const later = invokeInTurn<string>("content_update", "a", undefined, true);
    asked[0].refuse({
      kind: "cancelled",
      message: "The install was cancelled.",
    });
    await expect(running).rejects.toMatchObject({ kind: "cancelled" });
    await expect(waiting).rejects.toMatchObject({ kind: "cancelled" });
    await settled();
    expect(commands()).toEqual(["content_update", "content_switch"]);

    asked[1].answer("flipped");
    await expect(flip).resolves.toBe("flipped");
    await settled();
    expect(commands()).toEqual([
      "content_update",
      "content_switch",
      "content_update",
    ]);

    asked[2].answer("updated");
    await expect(later).resolves.toBe("updated");
  });

  test("a stop with nothing in turn does not touch the next run", async () => {
    stopWaitingRuns("a");
    const run = invokeInTurn<string>("content_install", "a", undefined, true);
    await settled();
    expect(commands()).toEqual(["content_install"]);
    asked[0].answer("installed");
    await expect(run).resolves.toBe("installed");
  });
});

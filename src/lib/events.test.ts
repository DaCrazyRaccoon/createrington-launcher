import { listen } from "@tauri-apps/api/event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { follow, onEvent } from "./events";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

type Handler = (event: { payload: unknown }) => void;

interface Listening {
  event: string;
  handler: Handler;
  unlisten: ReturnType<typeof vi.fn>;
  registered: () => void;
  refused: () => void;
}

const listening: Listening[] = [];

function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

beforeEach(() => {
  listening.length = 0;
  vi.mocked(listen).mockReset();
  vi.mocked(listen).mockImplementation(
    (event, handler) =>
      new Promise((resolve, reject) => {
        const unlisten = vi.fn();
        listening.push({
          event,
          handler: handler as Handler,
          unlisten,
          registered: () => resolve(unlisten),
          refused: () => reject(new Error("no window")),
        });
      }),
  );
});

describe("onEvent", () => {
  test("hands every payload to the listener until it is stopped", async () => {
    const heard: number[] = [];
    const stop = onEvent<number>("game-running", (count) => heard.push(count));
    listening[0].registered();
    await settled();

    listening[0].handler({ payload: 1 });
    listening[0].handler({ payload: 2 });
    stop();
    listening[0].handler({ payload: 3 });

    expect(listening[0].event).toBe("game-running");
    expect(heard).toEqual([1, 2]);
    expect(listening[0].unlisten).toHaveBeenCalledTimes(1);
  });

  test("stops listening when it was stopped before it was registered", async () => {
    const stop = onEvent<number>("game-running", () => undefined);
    stop();
    listening[0].registered();
    await settled();

    expect(listening[0].unlisten).toHaveBeenCalledTimes(1);
  });
});

describe("follow", () => {
  test("asks once, after the listener is registered", async () => {
    const ask = vi.fn(() => Promise.resolve(5));
    const heard: number[] = [];
    follow<number>("game-running", ask, (count) => heard.push(count));
    await settled();
    expect(ask).not.toHaveBeenCalled();

    listening[0].registered();
    await settled();
    listening[0].handler({ payload: 6 });
    await settled();

    expect(ask).toHaveBeenCalledTimes(1);
    expect(heard).toEqual([5, 6]);
  });

  test("drops the answer when an event came before it", async () => {
    let answer: (count: number) => void = () => undefined;
    const ask = () =>
      new Promise<number>((resolve) => {
        answer = resolve;
      });
    const heard: number[] = [];
    follow<number>("game-running", ask, (count) => heard.push(count));
    listening[0].registered();
    await settled();

    listening[0].handler({ payload: 7 });
    answer(5);
    await settled();

    expect(heard).toEqual([7]);
  });

  test("an event that does not concern the follower leaves the answer in", async () => {
    let answer: (count: number) => void = () => undefined;
    const ask = () =>
      new Promise<number>((resolve) => {
        answer = resolve;
      });
    const heard: number[] = [];
    follow<number>(
      "game-running",
      ask,
      (count) => heard.push(count),
      (count) => count < 10,
    );
    listening[0].registered();
    await settled();

    listening[0].handler({ payload: 70 });
    answer(5);
    await settled();

    expect(heard).toEqual([5]);
  });

  test("still asks when the events cannot be listened to", async () => {
    const heard: number[] = [];
    follow<number>(
      "game-running",
      () => Promise.resolve(5),
      (count) => heard.push(count),
    );
    listening[0].refused();
    await settled();

    expect(heard).toEqual([5]);
  });

  test("tells nothing once it is stopped", async () => {
    const ask = vi.fn(() => Promise.resolve(5));
    const heard: number[] = [];
    const stop = follow<number>("game-running", ask, (count) =>
      heard.push(count),
    );
    stop();
    listening[0].registered();
    await settled();
    listening[0].handler({ payload: 6 });

    expect(ask).not.toHaveBeenCalled();
    expect(heard).toEqual([]);
    expect(listening[0].unlisten).toHaveBeenCalledTimes(1);
  });
});

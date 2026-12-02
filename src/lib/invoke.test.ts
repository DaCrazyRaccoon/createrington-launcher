import { invoke as invokeCommand } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { invoke, invokeBytes, onUpdateRequired } from "./invoke";
import { logCommandFailure } from "./ui-log";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("./ui-log", () => ({ logCommandFailure: vi.fn() }));

const asked = vi.mocked(invokeCommand);
const REFUSED = { kind: "not-found", message: "There is no such file." };
const TOO_OLD = { kind: "update-required", message: "Update the launcher." };
const BYTES = new Uint8Array([1, 2, 3]);
const HEADERS = { "x-name": "clip" };

beforeEach(() => {
  asked.mockReset();
  vi.mocked(logCommandFailure).mockReset();
});

describe("invoke", () => {
  test("hands the command and its arguments to Tauri and answers what came back", async () => {
    asked.mockResolvedValue("done");

    await expect(invoke("thing_do", { name: "a" })).resolves.toBe("done");

    expect(asked).toHaveBeenCalledWith("thing_do", { name: "a" });
    expect(logCommandFailure).not.toHaveBeenCalled();
  });

  test("logs a failure under the command's name and passes it on", async () => {
    asked.mockRejectedValue(REFUSED);

    await expect(invoke("thing_do")).rejects.toBe(REFUSED);

    expect(logCommandFailure).toHaveBeenCalledWith("thing_do", REFUSED);
  });

  test("tells its listeners when the app asks for a newer launcher, and only then", async () => {
    const told = vi.fn();
    const stop = onUpdateRequired(told);

    asked.mockRejectedValue(REFUSED);
    await expect(invoke("thing_do")).rejects.toBe(REFUSED);
    expect(told).not.toHaveBeenCalled();

    asked.mockRejectedValue(TOO_OLD);
    await expect(invoke("thing_do")).rejects.toBe(TOO_OLD);
    expect(told).toHaveBeenCalledTimes(1);

    stop();
  });
});

describe("invokeBytes", () => {
  test("sends the bytes as the body of the command, with its headers", async () => {
    asked.mockResolvedValue("clip.webm");

    await expect(invokeBytes("video_save", BYTES, HEADERS)).resolves.toBe(
      "clip.webm",
    );

    expect(asked).toHaveBeenCalledWith("video_save", BYTES, {
      headers: HEADERS,
    });
  });

  test("logs a failure and reports a required update like any other command", async () => {
    const told = vi.fn();
    const stop = onUpdateRequired(told);
    asked.mockRejectedValue(TOO_OLD);

    await expect(invokeBytes("video_save", BYTES, HEADERS)).rejects.toBe(
      TOO_OLD,
    );

    expect(logCommandFailure).toHaveBeenCalledWith("video_save", TOO_OLD);
    expect(told).toHaveBeenCalledTimes(1);
    stop();
  });
});

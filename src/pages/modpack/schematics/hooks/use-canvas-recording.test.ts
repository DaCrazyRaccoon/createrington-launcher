import { act, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure, showSaved } from "@/components/toasts/show";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useCanvasRecording } from "./use-canvas-recording";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showSaved: vi.fn(),
}));

const SAVED_AS = "house 2026-11-24_20.00.00.webm";

class FakeRecorder {
  static supported: string[] = [];
  static made: FakeRecorder[] = [];
  static isTypeSupported(type: string) {
    return FakeRecorder.supported.includes(type);
  }

  ondataavailable: ((event: { data: Blob }) => void) | null = null;
  onstop: (() => void) | null = null;
  mimeType: string;
  running = false;

  constructor(
    readonly stream: unknown,
    options?: { mimeType: string },
  ) {
    this.mimeType = options?.mimeType ?? "";
    FakeRecorder.made.push(this);
  }

  start() {
    this.running = true;
  }

  stop() {
    this.running = false;
    this.ondataavailable?.({ data: new Blob([]) });
    this.ondataavailable?.({ data: new Blob(["clip"]) });
    this.onstop?.();
  }
}

function renderRecording(commands: Commands = {}, hasCanvas = true) {
  const captureStream = vi.fn((framesPerSecond: number) => ({
    framesPerSecond,
  }));
  const redraw = vi.fn();
  const recordingRef = { current: false };
  const canvas = { captureStream } as unknown as HTMLCanvasElement;
  const rendered = renderHookWith(
    () =>
      useCanvasRecording(
        { current: hasCanvas ? canvas : null },
        "house",
        redraw,
        recordingRef,
      ),
    commands,
  );
  return { ...rendered, captureStream, redraw, recordingRef };
}

beforeEach(() => {
  FakeRecorder.supported = ["video/webm;codecs=vp8", "video/webm"];
  FakeRecorder.made = [];
  vi.stubGlobal("MediaRecorder", FakeRecorder);
  vi.mocked(showFailure).mockReset();
  vi.mocked(showSaved).mockReset();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("useCanvasRecording", () => {
  test("records the canvas at sixty frames in the best format the window can write", () => {
    const { result, recordingRef, redraw } = renderRecording();

    act(() => result.current.toggle());

    const [recorder] = FakeRecorder.made;
    expect(recorder.stream).toEqual({ framesPerSecond: 60 });
    expect(recorder.mimeType).toBe("video/webm;codecs=vp8");
    expect(recorder.running).toBe(true);
    expect(result.current.recording).toBe(true);
    expect(recordingRef.current).toBe(true);
    expect(redraw).toHaveBeenCalled();
  });

  test("leaves the format to the window when it names none it supports", () => {
    FakeRecorder.supported = [];
    const { result } = renderRecording();

    act(() => result.current.toggle());

    expect(FakeRecorder.made[0].mimeType).toBe("");
  });

  test("stops on the second press, saves what it recorded and says where it went", async () => {
    const { result, backend, recordingRef } = renderRecording({
      video_save: SAVED_AS,
      video_reveal: null,
    });
    act(() => result.current.toggle());

    act(() => result.current.toggle());

    expect(result.current.recording).toBe(false);
    expect(recordingRef.current).toBe(false);
    expect(FakeRecorder.made).toHaveLength(1);
    await waitFor(() =>
      expect(showSaved).toHaveBeenCalledWith(
        "Saved to Videos",
        SAVED_AS,
        expect.objectContaining({ label: "Show" }),
      ),
    );
    expect(backend.argsOf("video_save")).toHaveLength(1);

    const [, , action] = vi.mocked(showSaved).mock.calls[0];
    act(() => action?.onClick());

    await waitFor(() =>
      expect(backend.argsOf("video_reveal")).toEqual([{ name: SAVED_AS }]),
    );
  });

  test("says why a recording could not be saved", async () => {
    const full = { kind: "io", message: "The disk is full." };
    const { result } = renderRecording({ video_save: fails(full) });
    act(() => result.current.toggle());

    act(() => result.current.toggle());

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(full));
    expect(showSaved).not.toHaveBeenCalled();
  });

  test("ends a recording that is running when the viewer closes", async () => {
    const { result, unmount, backend } = renderRecording({
      video_save: SAVED_AS,
    });
    act(() => result.current.toggle());

    unmount();

    expect(FakeRecorder.made[0].running).toBe(false);
    await waitFor(() => expect(backend.argsOf("video_save")).toHaveLength(1));
    await waitFor(() => expect(showSaved).toHaveBeenCalledTimes(1));
  });

  test("records nothing without a canvas", () => {
    const { result } = renderRecording({}, false);

    act(() => result.current.toggle());

    expect(FakeRecorder.made).toHaveLength(0);
    expect(result.current.recording).toBe(false);
  });
});

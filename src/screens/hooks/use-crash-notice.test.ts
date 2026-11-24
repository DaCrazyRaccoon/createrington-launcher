import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useCrashNotice } from "./use-crash-notice";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

function start(commands: Commands) {
  const shown = { onDiagnostics: vi.fn() };
  const rendered = renderHookWith(
    () => useCrashNotice(shown.onDiagnostics),
    commands,
  );
  return { ...rendered, shown };
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("useCrashNotice", () => {
  test("says once that the launcher crashed, and counts several crashes", async () => {
    const { rerender } = start({
      crash_last_take: { at: 1_792_764_922, message: "panicked", count: 3 },
    });

    await waitFor(() =>
      expect(showFailure).toHaveBeenCalledWith(
        "The launcher closed unexpectedly 3 times.",
        { label: "Diagnostics", onClick: expect.any(Function) },
      ),
    );

    rerender();
    expect(showFailure).toHaveBeenCalledTimes(1);
  });

  test("its button opens the diagnostics through the newest handler", async () => {
    const { shown, rerender } = start({
      crash_last_take: { at: 1_792_764_922, message: "panicked", count: 1 },
    });
    await waitFor(() => expect(showFailure).toHaveBeenCalledTimes(1));
    const first = shown.onDiagnostics;
    shown.onDiagnostics = vi.fn();
    rerender();

    vi.mocked(showFailure).mock.calls[0][1]?.onClick();

    expect(shown.onDiagnostics).toHaveBeenCalledTimes(1);
    expect(first).not.toHaveBeenCalled();
  });

  test("says nothing when the launcher did not crash, or the note cannot be read", async () => {
    const clean = start({ crash_last_take: null });
    await waitFor(() =>
      expect(clean.backend.argsOf("crash_last_take")).toHaveLength(1),
    );
    await act(async () => undefined);
    clean.unmount();

    const unreadable = start({
      crash_last_take: fails({ kind: "disk", message: "Unreadable" }),
    });
    await waitFor(() =>
      expect(unreadable.backend.argsOf("crash_last_take")).toHaveLength(1),
    );
    await act(async () => undefined);

    expect(showFailure).not.toHaveBeenCalled();
  });
});

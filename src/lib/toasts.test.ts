import { beforeEach, describe, expect, test, vi } from "vitest";
import { toast } from "@createrington/ui";
import { showFailure } from "./toasts";

vi.mock("@createrington/ui", () => ({
  toast: { custom: vi.fn(), dismiss: vi.fn() },
}));

vi.mock("../components/failure-toast", () => ({
  FailureToast: (props: { message: string }) => props.message,
}));

vi.mock("../components/finished-toast", () => ({
  FinishedToast: () => null,
}));

function shownMessage(): unknown {
  const [card] = vi.mocked(toast.custom).mock.lastCall ?? [];
  if (typeof card !== "function") return undefined;
  const element = card("") as { props: { message: string } };
  return element.props.message;
}

beforeEach(() => {
  vi.mocked(toast.custom).mockReset();
});

describe("showFailure", () => {
  test("shows the message of a typed failure", () => {
    showFailure({ kind: "folder", message: "Could not open the folder." });
    expect(toast.custom).toHaveBeenCalledTimes(1);
    expect(shownMessage()).toBe("Could not open the folder.");
  });

  test("falls back to a generic line for anything else", () => {
    showFailure(new Error("boom"));
    expect(shownMessage()).toBe("Something went wrong inside the launcher.");
  });

  test("gives every failure its own toast", () => {
    showFailure({ kind: "folder", message: "a" });
    showFailure({ kind: "folder", message: "b" });
    const ids = vi
      .mocked(toast.custom)
      .mock.calls.map(([, options]) => options?.id);
    expect(new Set(ids).size).toBe(2);
  });
});

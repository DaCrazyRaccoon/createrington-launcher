import { screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { ErrorBoundary } from "@/components/error-boundary";
import { logError } from "@/lib/uiLog";
import { renderWith } from "@/test/render";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));
vi.mock("@/lib/uiLog", async (original) => ({
  ...(await original<typeof import("@/lib/uiLog")>()),
  logError: vi.fn(),
}));

const PROBLEM = "The launcher ran into a problem. Close it and open it again.";

function Page({ broken }: { broken: boolean }) {
  if (broken) throw new Error("no such section");
  return <p>Overview</p>;
}

describe("ErrorBoundary", () => {
  beforeEach(() => {
    vi.mocked(logError).mockReset();
    vi.spyOn(console, "error").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test("shows what it wraps while that renders", () => {
    renderWith(
      <ErrorBoundary>
        <Page broken={false} />
      </ErrorBoundary>,
    );

    expect(screen.getByText("Overview")).toBeTruthy();
    expect(screen.queryByText(PROBLEM)).toBeNull();
  });

  test("tells the player to open the launcher again when a render throws", () => {
    renderWith(
      <ErrorBoundary>
        <Page broken />
      </ErrorBoundary>,
    );

    expect(screen.getByText(PROBLEM)).toBeTruthy();
    expect(screen.queryByText("Overview")).toBeNull();
  });

  test("writes the error and where it was thrown to the launcher log", () => {
    renderWith(
      <ErrorBoundary>
        <Page broken />
      </ErrorBoundary>,
    );

    expect(logError).toHaveBeenCalledOnce();
    const [level, source, error, where] = vi.mocked(logError).mock.calls[0];
    expect([level, source]).toEqual(["error", "render"]);
    expect(error).toEqual(new Error("no such section"));
    expect(where).toContain("Component stack:");
    expect(where).toContain("Page");
  });

  test("logs nothing while what it wraps renders", () => {
    renderWith(
      <ErrorBoundary>
        <Page broken={false} />
      </ErrorBoundary>,
    );

    expect(logError).not.toHaveBeenCalled();
  });

  test("still opens the log folder", async () => {
    const { user, backend } = renderWith(
      <ErrorBoundary>
        <Page broken />
      </ErrorBoundary>,
      { logs_open: null },
    );

    await user.click(
      screen.getByRole("button", { name: "Open the log folder" }),
    );

    await waitFor(() => expect(backend.argsOf("logs_open")).toHaveLength(1));
  });
});

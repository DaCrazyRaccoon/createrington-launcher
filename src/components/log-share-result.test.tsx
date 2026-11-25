import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { LogShareResult } from "@/components/log-share-result";
import type { LogShareState } from "@/hooks/use-log-share";
import { renderWith } from "@/test/render";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const URL = "https://mclo.gs/AbCdEf";
const SHARED: LogShareState = { status: "shared", url: URL };

describe("LogShareResult", () => {
  test("shows nothing before a log was shared and while one is being shared", () => {
    const { container, rerender } = renderWith(
      <LogShareResult state={{ status: "idle" }} />,
    );
    expect(container.textContent).toBe("");

    rerender(<LogShareResult state={{ status: "sharing", run: 1 }} />);

    expect(container.textContent).toBe("");
  });

  test("says why the log could not be shared", () => {
    renderWith(
      <LogShareResult
        state={{ status: "failed", message: "mclo.gs did not answer." }}
      />,
    );

    expect(screen.getByText("mclo.gs did not answer.")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  test("shows the link without its scheme and opens it in the browser", async () => {
    const { user, backend } = renderWith(<LogShareResult state={SHARED} />, {
      link_open: null,
    });

    await user.click(screen.getByRole("button", { name: "mclo.gs/AbCdEf" }));

    await waitFor(() =>
      expect(backend.argsOf("link_open")).toEqual([{ url: URL }]),
    );
  });

  test("copies the whole link and says so", async () => {
    const { user } = renderWith(<LogShareResult state={SHARED} />);

    await user.click(screen.getByRole("button", { name: "Copy link" }));

    expect(await screen.findByRole("button", { name: "Copied" })).toBeTruthy();
    expect(await navigator.clipboard.readText()).toBe(URL);
  });

  test("offers to copy again for another link", async () => {
    const { user, rerender } = renderWith(<LogShareResult state={SHARED} />);
    await user.click(screen.getByRole("button", { name: "Copy link" }));
    await screen.findByRole("button", { name: "Copied" });

    rerender(
      <LogShareResult
        state={{ status: "shared", url: "https://mclo.gs/other" }}
      />,
    );

    expect(screen.getByRole("button", { name: "Copy link" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "mclo.gs/other" })).toBeTruthy();
  });
});

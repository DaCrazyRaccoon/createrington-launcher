import { emit } from "@tauri-apps/api/event";
import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { renderWith } from "@/test/render";
import { AddAccountDialog } from "./AddAccountDialog";

function renderDialog(open: boolean, step: string | null = null) {
  const onCancel = vi.fn();
  const rendered = renderWith(
    <AddAccountDialog open={open} onCancel={onCancel} />,
    { auth_step: step },
  );
  return { ...rendered, onCancel };
}

describe("AddAccountDialog", () => {
  test("waits for the browser until the launcher reports a step of the sign-in", async () => {
    const { backend } = renderDialog(true);
    await waitFor(() => expect(backend.argsOf("auth_step")).toHaveLength(1));

    const dialog = screen.getByRole("alertdialog", { name: "Add an account" });
    expect(within(dialog).getByText("Waiting for the browser")).toBeTruthy();

    await act(() => emit("sign-in-step", "xbox-live"));

    expect(within(dialog).getByText("Signing in")).toBeTruthy();
    expect(within(dialog).queryByText("Waiting for the browser")).toBeNull();
  });

  test("picks up a sign-in that is already under way", async () => {
    renderDialog(true, "minecraft");

    expect(await screen.findByText("Signing in")).toBeTruthy();
  });

  test("cancels on its button and on Escape", async () => {
    const { user, onCancel, backend } = renderDialog(true);
    await waitFor(() => expect(backend.argsOf("auth_step")).toHaveLength(1));

    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await user.keyboard("{Escape}");

    expect(onCancel).toHaveBeenCalledTimes(2);
  });

  test("is not there and follows no sign-in while it is closed", async () => {
    const { backend } = renderDialog(false);
    await act(async () => undefined);

    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(backend.argsOf("auth_step")).toHaveLength(0);
  });
});

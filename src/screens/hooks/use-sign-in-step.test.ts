import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSignInStep } from "./use-sign-in-step";

function start(active: boolean, commands: Commands = { auth_step: null }) {
  const shown = { active };
  const rendered = renderHookWith(() => useSignInStep(shown.active), commands);
  return {
    ...rendered,
    become: (next: boolean) => {
      shown.active = next;
      rendered.rerender();
    },
  };
}

async function listening(backend: { argsOf: (command: string) => unknown[] }) {
  await waitFor(() => expect(backend.argsOf("auth_step")).toHaveLength(1));
  await act(async () => undefined);
}

describe("useSignInStep", () => {
  test("asks nothing and reports no step while no sign-in is on", async () => {
    const { result, backend } = start(false);
    await act(async () => undefined);

    expect(result.current).toBeNull();
    expect(backend.argsOf("auth_step")).toHaveLength(0);
  });

  test("starts from the step the sign-in is at", async () => {
    const { result } = start(true, { auth_step: "xbox-live" });

    await waitFor(() => expect(result.current).toBe("xbox-live"));
  });

  test("follows the steps forward and never back", async () => {
    const { result, backend } = start(true);
    await listening(backend);

    await act(() => emit("sign-in-step", "minecraft"));
    expect(result.current).toBe("minecraft");

    await act(() => emit("sign-in-step", "microsoft"));
    expect(result.current).toBe("minecraft");

    await act(() => emit("sign-in-step", null));
    expect(result.current).toBe("minecraft");

    await act(() => emit("sign-in-step", "membership"));
    expect(result.current).toBe("membership");
  });

  test("forgets the step when the sign-in ends, so the next one starts over", async () => {
    const { result, backend, become } = start(true);
    await listening(backend);
    await act(() => emit("sign-in-step", "profile"));

    become(false);
    expect(result.current).toBeNull();

    become(true);
    await waitFor(() => expect(backend.argsOf("auth_step")).toHaveLength(2));
    await act(async () => undefined);
    expect(result.current).toBeNull();

    await act(() => emit("sign-in-step", "microsoft"));
    expect(result.current).toBe("microsoft");
  });
});

import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Membership } from "@/lib/auth";
import {
  clearCurseforgeKey,
  setCurseforgeKey,
  type CurseforgeAccess,
} from "@/lib/curseforge";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useCurseforgeAccess } from "./use-curseforge-access";

function start(commands: Commands, membership: Membership = "member") {
  const shown = { membership };
  const rendered = renderHookWith(
    () => useCurseforgeAccess(shown.membership),
    commands,
  );
  return {
    ...rendered,
    become: (next: Membership) => {
      shown.membership = next;
      rendered.rerender();
    },
  };
}

describe("useCurseforgeAccess", () => {
  test("is unknown until the launcher says which way CurseForge is asked", async () => {
    const answer = deferred<CurseforgeAccess>();
    const { result } = start({ curseforge_access: () => answer.promise });
    expect(result.current).toBeNull();

    await act(async () => answer.resolve("app"));

    expect(result.current).toBe("app");
  });

  test("asks again when the membership changes", async () => {
    const { result, backend, become } = start({ curseforge_access: "app" });
    await waitFor(() => expect(result.current).toBe("app"));

    backend.answer("curseforge_access", "none");
    become("not-a-member");

    await waitFor(() => expect(result.current).toBe("none"));
    expect(backend.argsOf("curseforge_access")).toHaveLength(2);
  });

  test("asks again when the player sets or clears their key", async () => {
    const { result, backend } = start({
      curseforge_access: "none",
      curseforge_key_set: "set",
      curseforge_key_clear: "none",
    });
    await waitFor(() => expect(result.current).toBe("none"));

    backend.answer("curseforge_access", "key");
    await act(() => setCurseforgeKey("a-key"));
    await waitFor(() => expect(result.current).toBe("key"));

    backend.answer("curseforge_access", "none");
    await act(() => clearCurseforgeKey());
    await waitFor(() => expect(result.current).toBe("none"));
    expect(backend.argsOf("curseforge_access")).toHaveLength(3);
  });

  test("drops an answer that was asked for before the membership changed", async () => {
    const early = deferred<CurseforgeAccess>();
    const { result, backend, become } = start({
      curseforge_access: () => early.promise,
    });

    backend.answer("curseforge_access", "none");
    become("banned");
    await waitFor(() => expect(result.current).toBe("none"));

    await act(async () => early.resolve("app"));
    expect(result.current).toBe("none");
  });

  test("keeps the last answer when the launcher cannot be asked", async () => {
    const { result, backend, become } = start({ curseforge_access: "app" });
    await waitFor(() => expect(result.current).toBe("app"));

    backend.answer(
      "curseforge_access",
      fails({ kind: "disk", message: "Unreadable" }),
    );
    become("banned");
    await waitFor(() =>
      expect(backend.argsOf("curseforge_access")).toHaveLength(2),
    );
    await act(async () => undefined);

    expect(result.current).toBe("app");
  });
});

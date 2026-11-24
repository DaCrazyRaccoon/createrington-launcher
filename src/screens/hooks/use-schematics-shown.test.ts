import { act, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test } from "vitest";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSchematicsShown } from "./use-schematics-shown";

function start(commands: Commands, playing = false) {
  const shown = { instance: "first", playing };
  const rendered = renderHookWith(
    () => useSchematicsShown(shown.instance, shown.playing),
    commands,
  );
  return {
    ...rendered,
    show: (next: Partial<typeof shown>) => {
      Object.assign(shown, next);
      rendered.rerender();
    },
  };
}

describe("useSchematicsShown", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  afterEach(() => {
    localStorage.clear();
  });

  test("hides the page until the launcher says the instance has schematics, and remembers the answer", async () => {
    const answer = deferred<boolean>();
    const { result } = start({ schematics_shown: () => answer.promise });
    expect(result.current).toBe(false);

    await act(async () => answer.resolve(true));

    expect(result.current).toBe(true);
    expect(localStorage.getItem("schematics-shown:first")).toBe("true");
  });

  test("starts from what was remembered for the instance, then follows the launcher", async () => {
    localStorage.setItem("schematics-shown:first", "true");
    const answer = deferred<boolean>();
    const { result } = start({ schematics_shown: () => answer.promise });
    expect(result.current).toBe(true);

    await act(async () => answer.resolve(false));

    expect(result.current).toBe(false);
    expect(localStorage.getItem("schematics-shown:first")).toBe("false");
  });

  test("does not ask while the game runs, and asks once it has stopped", async () => {
    const { result, backend, show } = start({ schematics_shown: true }, true);
    await act(async () => undefined);
    expect(backend.argsOf("schematics_shown")).toHaveLength(0);
    expect(result.current).toBe(false);

    show({ playing: false });

    await waitFor(() => expect(result.current).toBe(true));
    expect(backend.argsOf("schematics_shown")).toEqual([{ instance: "first" }]);
  });

  test("shows what was remembered for another instance as soon as it is opened", async () => {
    localStorage.setItem("schematics-shown:second", "true");
    const second = deferred<boolean>();
    const { result, show } = start({
      schematics_shown: ({ instance }: Args) =>
        instance === "first" ? false : second.promise,
    });
    await waitFor(() =>
      expect(localStorage.getItem("schematics-shown:first")).toBe("false"),
    );

    show({ instance: "second" });
    expect(result.current).toBe(true);

    await act(async () => second.resolve(false));
    expect(result.current).toBe(false);
  });

  test("an answer for the instance that was left is neither shown nor remembered", async () => {
    const first = deferred<boolean>();
    const { result, show } = start({
      schematics_shown: ({ instance }: Args) =>
        instance === "first" ? first.promise : false,
    });

    show({ instance: "second" });
    await waitFor(() =>
      expect(localStorage.getItem("schematics-shown:second")).toBe("false"),
    );
    await act(async () => first.resolve(true));

    expect(result.current).toBe(false);
    expect(localStorage.getItem("schematics-shown:first")).toBeNull();
  });

  test("keeps what was remembered when the launcher cannot be asked", async () => {
    localStorage.setItem("schematics-shown:first", "true");
    const { result, backend } = start({
      schematics_shown: fails({ kind: "disk", message: "Unreadable" }),
    });

    await waitFor(() =>
      expect(backend.argsOf("schematics_shown")).toHaveLength(1),
    );
    await act(async () => undefined);

    expect(result.current).toBe(true);
    expect(localStorage.getItem("schematics-shown:first")).toBe("true");
  });
});

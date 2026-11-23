import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test } from "vitest";
import type { Refusal } from "@/lib/draft";
import { useDraft, type Draft } from "./use-draft";

(
  globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
).IS_REACT_ACT_ENVIRONMENT = true;

type Values = { own: boolean; value: number };

let root: Root | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
});

function mount(store: () => Promise<void> = () => Promise.resolve()): {
  show: (stored: Values) => void;
  draft: () => Draft<Values>;
} {
  let latest: Draft<Values> | null = null;
  function Probe({ stored }: { stored: Values }) {
    latest = useDraft(stored, "scope", store);
    return null;
  }
  const mounted = createRoot(document.createElement("div"));
  root = mounted;
  return {
    show: (stored) =>
      act(() => mounted.render(createElement(Probe, { stored }))),
    draft: () => {
      if (!latest) throw new Error("nothing rendered");
      return latest;
    },
  };
}

describe("useDraft", () => {
  test("a field changed to undefined leaves the pending changes", () => {
    const form = mount();
    form.show({ own: false, value: 4 });
    act(() => form.draft().change({ own: true, value: 6 }));
    expect(form.draft().changed).toBe(true);

    act(() => form.draft().change({ own: false, value: undefined }));
    expect(form.draft().changed).toBe(false);
    expect(form.draft().values).toEqual({ own: false, value: 4 });
  });

  test("a dropped field follows what is stored when that moves", () => {
    const form = mount();
    form.show({ own: false, value: 4 });
    act(() => form.draft().change({ own: true, value: 6 }));
    act(() => form.draft().change({ own: false, value: undefined }));

    form.show({ own: false, value: 8 });

    expect(form.draft().changed).toBe(false);
    expect(form.draft().values).toEqual({ own: false, value: 8 });
  });

  test("a refusal the store throws stays until its field changes", async () => {
    const refused: Refusal<Values> = { field: "value", message: "No value" };
    const form = mount(() => Promise.reject(refused));
    form.show({ own: false, value: 4 });
    act(() => form.draft().change({ own: true }));

    await act(async () => form.draft().save());
    expect(form.draft().refusal).toEqual(refused);

    act(() => form.draft().change({ own: false }));
    expect(form.draft().refusal).toEqual(refused);
    act(() => form.draft().change({ value: undefined }));
    expect(form.draft().refusal).toBeNull();
  });
});

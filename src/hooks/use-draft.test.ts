import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Refusal } from "@/lib/draft";
import { renderHookWith } from "@/test/render";
import { useDraft, type Draft, type Store } from "./use-draft";

type Values = { own: boolean; value: number };

function mount(
  first: Values,
  store: Store<Values> = () => Promise.resolve(),
): {
  show: (stored: Values) => void;
  draft: () => Draft<Values>;
} {
  const shown = { stored: first };
  const { result, rerender } = renderHookWith(() =>
    useDraft(shown.stored, "scope", store),
  );
  return {
    show: (stored) => {
      shown.stored = stored;
      rerender();
    },
    draft: () => result.current,
  };
}

describe("useDraft", () => {
  test("a field changed to undefined leaves the pending changes", () => {
    const form = mount({ own: false, value: 4 });
    act(() => form.draft().change({ own: true, value: 6 }));
    expect(form.draft().changed).toBe(true);

    act(() => form.draft().change({ own: false, value: undefined }));
    expect(form.draft().changed).toBe(false);
    expect(form.draft().values).toEqual({ own: false, value: 4 });
  });

  test("a dropped field follows what is stored when that moves", () => {
    const form = mount({ own: false, value: 4 });
    act(() => form.draft().change({ own: true, value: 6 }));
    act(() => form.draft().change({ own: false, value: undefined }));

    form.show({ own: false, value: 8 });

    expect(form.draft().changed).toBe(false);
    expect(form.draft().values).toEqual({ own: false, value: 8 });
  });

  test("a refusal the store throws stays until its field changes", async () => {
    const refused: Refusal<Values> = { field: "value", message: "No value" };
    const form = mount({ own: false, value: 4 }, () => Promise.reject(refused));
    act(() => form.draft().change({ own: true }));

    await act(async () => form.draft().save());
    expect(form.draft().refusal).toEqual(refused);

    act(() => form.draft().change({ own: false }));
    expect(form.draft().refusal).toEqual(refused);
    act(() => form.draft().change({ value: undefined }));
    expect(form.draft().refusal).toBeNull();
  });
});

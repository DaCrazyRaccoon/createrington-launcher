import { act } from "@testing-library/react";
import { expect, test } from "vitest";
import { renderHookWith } from "@/test/render";
import { useSettingsDialog } from "./use-settings-dialog";

test("starts closed and not loaded, on the game section", () => {
  const { result } = renderHookWith(() => useSettingsDialog());

  expect(result.current.open).toBe(false);
  expect(result.current.loaded).toBe(false);
  expect(result.current.section).toBe("game");
});

test("opens on the section that was asked for, and on the last one when none was", () => {
  const { result } = renderHookWith(() => useSettingsDialog());

  act(() => result.current.show("account"));
  expect(result.current.open).toBe(true);
  expect(result.current.section).toBe("account");

  act(() => result.current.hide());
  act(() => result.current.show());
  expect(result.current.open).toBe(true);
  expect(result.current.section).toBe("account");
});

test("stays loaded once it was opened, also after it is hidden", () => {
  const { result } = renderHookWith(() => useSettingsDialog());

  act(() => result.current.show());
  expect(result.current.loaded).toBe(true);

  act(() => result.current.hide());
  expect(result.current.open).toBe(false);
  expect(result.current.loaded).toBe(true);
});

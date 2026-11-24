import { emit } from "@tauri-apps/api/event";
import { act } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useFileDrop } from "@/hooks/use-file-drop";
import { renderHookWith } from "@/test/render";

const AT = { x: 10, y: 20 };

async function listening() {
  await act(async () => {
    await new Promise((done) => setTimeout(done, 0));
  });
}

test("says a file is over the window from the moment it enters until it leaves", async () => {
  const { result } = renderHookWith(() => useFileDrop(true, vi.fn()));
  await listening();
  expect(result.current).toBe(false);

  await act(() =>
    emit("tauri://drag-enter", { paths: ["C:/mods/a.jar"], position: AT }),
  );
  expect(result.current).toBe(true);

  await act(() => emit("tauri://drag-over", { position: AT }));
  expect(result.current).toBe(true);

  await act(() => emit("tauri://drag-leave", null));
  expect(result.current).toBe(false);
});

test("hands over every dropped path and stops saying a file is over the window", async () => {
  const onDrop = vi.fn();
  const { result } = renderHookWith(() => useFileDrop(true, onDrop));
  await listening();

  await act(() =>
    emit("tauri://drag-enter", { paths: ["C:/mods/a.jar"], position: AT }),
  );
  await act(() =>
    emit("tauri://drag-drop", {
      paths: ["C:/mods/a.jar", "C:/mods/b.jar"],
      position: AT,
    }),
  );

  expect(onDrop).toHaveBeenCalledWith(["C:/mods/a.jar", "C:/mods/b.jar"]);
  expect(result.current).toBe(false);
});

test("a drop without a file is not handed over", async () => {
  const onDrop = vi.fn();
  renderHookWith(() => useFileDrop(true, onDrop));
  await listening();

  await act(() => emit("tauri://drag-drop", { paths: [], position: AT }));

  expect(onDrop).not.toHaveBeenCalled();
});

test("hears nothing while it is not active", async () => {
  const onDrop = vi.fn();
  const { result } = renderHookWith(() => useFileDrop(false, onDrop));
  await listening();

  await act(() =>
    emit("tauri://drag-enter", { paths: ["C:/mods/a.jar"], position: AT }),
  );
  await act(() =>
    emit("tauri://drag-drop", { paths: ["C:/mods/a.jar"], position: AT }),
  );

  expect(result.current).toBe(false);
  expect(onDrop).not.toHaveBeenCalled();
});

test("lets go of the window when it stops being active", async () => {
  const onDrop = vi.fn();
  let active = true;
  const { result, rerender } = renderHookWith(() =>
    useFileDrop(active, onDrop),
  );
  await listening();
  await act(() =>
    emit("tauri://drag-enter", { paths: ["C:/mods/a.jar"], position: AT }),
  );
  expect(result.current).toBe(true);

  active = false;
  rerender();
  expect(result.current).toBe(false);

  await act(() =>
    emit("tauri://drag-drop", { paths: ["C:/mods/a.jar"], position: AT }),
  );
  expect(onDrop).not.toHaveBeenCalled();
});

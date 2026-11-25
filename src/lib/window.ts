import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "./invoke";

export function showWindow(): Promise<void> {
  return invoke<void>("window_show");
}

export function minimizeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().minimize());
}

export function toggleMaximizeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().toggleMaximize());
}

export function closeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().close());
}

export function onCloseRequested(refuses: () => boolean): () => void {
  const listening = getCurrentWindow().onCloseRequested((event) => {
    if (refuses()) event.preventDefault();
  });
  return () => {
    void listening.then((stop) => stop());
  };
}

export function isWindowMaximized(): Promise<boolean> {
  return Promise.resolve().then(() => getCurrentWindow().isMaximized());
}

export type FileDrop =
  { type: "enter" } | { type: "leave" } | { type: "drop"; paths: string[] };

export function onFileDrop(listener: (drop: FileDrop) => void): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  Promise.resolve()
    .then(() =>
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (gone) return;
        if (payload.type === "drop") {
          listener({ type: "drop", paths: payload.paths });
        } else if (payload.type !== "over") {
          listener({ type: payload.type });
        }
      }),
    )
    .then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    })
    .catch(() => undefined);
  return () => {
    gone = true;
    stop?.();
  };
}

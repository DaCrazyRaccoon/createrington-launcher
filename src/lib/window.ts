import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "./invoke";

export function showWindow(): Promise<void> {
  return invoke<void>("window_show");
}

export function reloadWindow() {
  window.location.reload();
}

export function reloadWindowWith(name: string, value: string) {
  const address = new URL(window.location.href);
  address.searchParams.set(name, value);
  window.location.replace(address);
}

// Outside Tauri (pnpm dev:web) getCurrentWindow throws: called inside then(), it rejects
// as a command does.
export function minimizeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().minimize());
}

export function toggleMaximizeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().toggleMaximize());
}

export function closeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().close());
}

const refusals = new Set<() => boolean>();

export function hideWindowForGame(): Promise<boolean> {
  return invoke<boolean>("window_hide_for_game");
}

export function onCloseRequested(refuses: () => boolean): () => void {
  refusals.add(refuses);
  return () => {
    refusals.delete(refuses);
  };
}

export function followCloseRequests(): () => void {
  const listening = Promise.resolve().then(() =>
    getCurrentWindow().onCloseRequested(async (event) => {
      if ([...refusals].some((refuses) => refuses())) {
        event.preventDefault();
        return;
      }
      const hidden = await hideWindowForGame().catch(() => false);
      if (hidden) event.preventDefault();
    }),
  );
  return () => {
    listening.then((stop) => stop()).catch(() => undefined);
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

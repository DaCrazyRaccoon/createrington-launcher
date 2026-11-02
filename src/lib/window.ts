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

import { getCurrentWindow } from "@tauri-apps/api/window";

export function minimizeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().minimize());
}

export function toggleMaximizeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().toggleMaximize());
}

export function closeWindow(): Promise<void> {
  return Promise.resolve().then(() => getCurrentWindow().close());
}

export function isWindowMaximized(): Promise<boolean> {
  return Promise.resolve().then(() => getCurrentWindow().isMaximized());
}

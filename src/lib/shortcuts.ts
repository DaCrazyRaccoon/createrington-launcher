import { listen } from "@tauri-apps/api/event";
import type { LaunchRequest } from "./generated/LaunchRequest";
import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export type { LaunchRequest };
export type { ShortcutFailure } from "./generated/ShortcutFailure";

const LAUNCH_EVENT = "launch-request";

export function createShortcut(
  instance: string,
  name: string,
  server: string | null = null,
): Promise<string | null> {
  return invokeFor<string | null>("shortcut_create", instance, {
    name,
    server,
  });
}

export function takeLaunchRequest(): Promise<LaunchRequest | null> {
  return invoke<LaunchRequest | null>("launch_request_take");
}

export function onLaunchRequest(listener: () => void): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  listen(LAUNCH_EVENT, listener)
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

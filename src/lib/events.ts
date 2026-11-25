import { listen } from "@tauri-apps/api/event";
import type { EventName } from "./generated/EventName";

export function onEvent<T>(
  event: EventName,
  listener: (payload: T) => void,
): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  listen<T>(event, (told) => {
    if (!gone) listener(told.payload);
  })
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

export function follow<T>(
  event: EventName,
  ask: () => Promise<T>,
  listener: (now: T) => void,
  concerns: (now: T) => boolean = () => true,
): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  let told = false;
  listen<T>(event, ({ payload }) => {
    if (gone || !concerns(payload)) return;
    told = true;
    listener(payload);
  })
    .then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    })
    .catch(() => undefined)
    .then(() => (gone ? undefined : ask()))
    .then((now) => {
      if (now !== undefined && !gone && !told) listener(now);
    })
    .catch(() => undefined);
  return () => {
    gone = true;
    stop?.();
  };
}

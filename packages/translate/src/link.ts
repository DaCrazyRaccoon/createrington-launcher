import type { Messages } from "@lingui/core";
import type { Values } from "./probe/record";
import type { Place, TextKind } from "./probe/scan";

export interface Shown {
  id: string;
  kind: TextKind;
  place: Place;
  values: Values[];
}

export type FromProbe =
  | { type: "ready"; language: string }
  | { type: "screen"; texts: Shown[] }
  | { type: "picked"; id: string };

export type FromWindow =
  | { type: "here" }
  | { type: "select"; id: string | null }
  | { type: "language"; code: string }
  | { type: "texts"; messages: Messages }
  | { type: "bye" };

export interface Link<Out, In> {
  send(message: Out): void;
  listen(listener: (message: In) => void): () => void;
  close(): void;
}

export type ProbeLink = Link<FromProbe, FromWindow>;
export type WindowLink = Link<FromWindow, FromProbe>;

const CHANNEL = "createrington-translate";

function linkAs<Out, In>(side: string): Link<Out, In> {
  const channel = new BroadcastChannel(CHANNEL);
  return {
    send: (message) => channel.postMessage({ side, message }),
    listen(listener) {
      const hear = (event: MessageEvent<{ side: string; message: In }>) => {
        if (event.data.side !== side) listener(event.data.message);
      };
      channel.addEventListener("message", hear);
      return () => channel.removeEventListener("message", hear);
    },
    close: () => channel.close(),
  };
}

export const linkOfProbe = (): ProbeLink => linkAs("probe");
export const linkOfWindow = (): WindowLink => linkAs("window");

export function linkedPair(): { probe: ProbeLink; window: WindowLink } {
  const probeHears = new Set<(message: FromWindow) => void>();
  const windowHears = new Set<(message: FromProbe) => void>();
  const end = <Out, In>(
    mine: Set<(message: In) => void>,
    theirs: Set<(message: Out) => void>,
  ): Link<Out, In> => ({
    send: (message) => {
      for (const listener of [...theirs]) listener(message);
    },
    listen(listener) {
      mine.add(listener);
      return () => mine.delete(listener);
    },
    close: () => mine.clear(),
  });
  return {
    probe: end(probeHears, windowHears),
    window: end(windowHears, probeHears),
  };
}

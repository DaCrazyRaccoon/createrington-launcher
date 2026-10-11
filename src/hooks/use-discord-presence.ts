import { useEffect, useRef, useState } from "react";
import { getDiscordPresence, setDiscordPresence } from "../lib/launcher";

export interface DiscordPresence {
  on: boolean | null;
  turn: (on: boolean) => void;
}

export function useDiscordPresence(): DiscordPresence {
  const [on, setOn] = useState<boolean | null>(null);
  const request = useRef(0);

  useEffect(() => {
    const current = ++request.current;
    const show = (loaded: boolean | null) => {
      if (current === request.current) setOn(loaded);
    };
    getDiscordPresence()
      .then(show)
      .catch(() => show(null));
  }, []);

  return {
    on,
    turn(wanted) {
      const current = ++request.current;
      setOn(wanted);
      const show = (stored: boolean | null) => {
        if (current === request.current) setOn(stored);
      };
      setDiscordPresence(wanted)
        .then(show)
        .catch(() =>
          getDiscordPresence()
            .then(show)
            .catch(() => show(null)),
        );
    },
  };
}

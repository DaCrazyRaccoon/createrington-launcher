import { useEffect, useRef, useState } from "react";
import { getContentManagement, setContentManagement } from "../lib/game";

export interface ContentManagement {
  on: boolean | null;
  turn: (on: boolean) => void;
}

export function useContentManagement(
  instance: string,
  removals: number,
): ContentManagement {
  const [on, setOn] = useState<boolean | null>(null);
  const [shown, setShown] = useState(instance);
  const request = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setOn(null);
  }

  useEffect(() => {
    const current = ++request.current;
    const show = (loaded: boolean | null) => {
      if (current === request.current) setOn(loaded);
    };
    getContentManagement(instance)
      .then(show)
      .catch(() => show(null));
  }, [instance, removals]);

  return {
    on,
    turn(wanted) {
      const current = ++request.current;
      setOn(wanted);
      const show = (stored: boolean | null) => {
        if (current === request.current) setOn(stored);
      };
      setContentManagement(instance, wanted)
        .then(show)
        .catch(() =>
          getContentManagement(instance)
            .then(show)
            .catch(() => show(null)),
        );
    },
  };
}

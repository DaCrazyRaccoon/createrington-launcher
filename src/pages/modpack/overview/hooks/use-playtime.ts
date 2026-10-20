import { useEffect, useRef, useState } from "react";
import { getPlaytime, type Playtime } from "@/lib/game";

export function usePlaytime(
  instance: string,
  playing: boolean,
): Playtime | null {
  const [playtime, setPlaytime] = useState<Playtime | null>(null);
  const [shown, setShown] = useState(instance);
  const request = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setPlaytime(null);
  }

  useEffect(() => {
    const current = ++request.current;
    getPlaytime(instance)
      .then((loaded) => {
        if (current === request.current) setPlaytime(loaded);
      })
      .catch(() => undefined);
  }, [instance, playing]);

  return playtime;
}

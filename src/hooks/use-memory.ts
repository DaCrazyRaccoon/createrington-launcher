import { useEffect, useRef, useState } from "react";
import { getMemory, setMemory, type MemorySetting } from "../lib/game";

export interface Memory {
  setting: MemorySetting | null;
  move: (memoryMb: number) => void;
  choose: (memoryMb: number) => void;
}

export function useMemory(removals: number): Memory {
  const [setting, setSetting] = useState<MemorySetting | null>(null);
  const request = useRef(0);

  useEffect(() => {
    getMemory()
      .then(setSetting)
      .catch(() => setSetting(null));
  }, [removals]);

  return {
    setting,
    move(memoryMb) {
      setSetting((now) => now && { ...now, memoryMb });
    },
    choose(memoryMb) {
      const current = ++request.current;
      const show = (stored: MemorySetting) => {
        if (current === request.current) setSetting(stored);
      };
      setMemory(memoryMb)
        .then(show)
        .catch(() =>
          getMemory()
            .then(show)
            .catch(() => undefined),
        );
    },
  };
}

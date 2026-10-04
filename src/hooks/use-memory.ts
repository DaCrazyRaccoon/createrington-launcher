import { useEffect, useRef, useState } from "react";
import { getMemory, setMemory, type MemorySetting } from "../lib/game";
import type { PackAction } from "../lib/install";

export interface Memory {
  setting: MemorySetting | null;
  move: (memoryMb: number) => void;
  choose: (memoryMb: number) => void;
}

export function useMemory(action: PackAction): Memory {
  const [setting, setSetting] = useState<MemorySetting | null>(null);
  const request = useRef(0);

  useEffect(() => {
    getMemory()
      .then(setSetting)
      .catch(() => setSetting(null));
  }, [action]);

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

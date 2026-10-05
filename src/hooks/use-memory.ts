import { useEffect, useRef, useState } from "react";
import {
  getMemory,
  setCustomMemory,
  setLauncherMemory,
  type MemorySettings,
} from "../lib/game";

export interface Memory {
  settings: MemorySettings | null;
  moveLauncher: (memoryMb: number) => void;
  chooseLauncher: (memoryMb: number) => void;
  moveCustom: (memoryMb: number) => void;
  chooseCustom: (memoryMb: number | null) => void;
}

export function useMemory(removals: number): Memory {
  const [settings, setSettings] = useState<MemorySettings | null>(null);
  const wanted = useRef<MemorySettings | null>(null);
  const request = useRef(0);

  useEffect(() => {
    const current = ++request.current;
    const show = (loaded: MemorySettings | null) => {
      if (current !== request.current) return;
      wanted.current = loaded;
      setSettings(loaded);
    };
    getMemory()
      .then(show)
      .catch(() => show(null));
  }, [removals]);

  function store(
    change: Partial<MemorySettings>,
    save: () => Promise<MemorySettings>,
  ) {
    const current = ++request.current;
    wanted.current = wanted.current && { ...wanted.current, ...change };
    const show = (answer: MemorySettings | null) => {
      if (current !== request.current) return;
      wanted.current = answer;
      if (answer) setSettings(answer);
    };
    save()
      .then(show)
      .catch(() =>
        getMemory()
          .then(show)
          .catch(() => show(null)),
      );
  }

  return {
    settings,
    moveLauncher(memoryMb) {
      setSettings((now) => now && { ...now, launcherMb: memoryMb });
    },
    chooseLauncher(memoryMb) {
      if (wanted.current?.launcherMb === memoryMb) return;
      store({ launcherMb: memoryMb }, () => setLauncherMemory(memoryMb));
    },
    moveCustom(memoryMb) {
      setSettings((now) => now && { ...now, customMb: memoryMb });
    },
    chooseCustom(memoryMb) {
      if (wanted.current?.customMb === memoryMb) return;
      setSettings((now) => now && { ...now, customMb: memoryMb });
      store({ customMb: memoryMb }, () => setCustomMemory(memoryMb));
    },
  };
}

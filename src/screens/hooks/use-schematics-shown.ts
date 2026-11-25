import { useEffect, useState } from "react";
import { areSchematicsShown } from "@/lib/schematics";

const STORAGE_PREFIX = "schematics-shown:";

function wasShown(instance: string): boolean {
  try {
    return localStorage.getItem(STORAGE_PREFIX + instance) === "true";
  } catch {
    return false;
  }
}

function store(instance: string, shown: boolean) {
  try {
    localStorage.setItem(STORAGE_PREFIX + instance, String(shown));
  } catch {
    return;
  }
}

export function useSchematicsShown(
  instance: string,
  playing: boolean,
): boolean {
  const [shown, setShown] = useState(() => wasShown(instance));
  const [seenInstance, setSeenInstance] = useState(instance);
  if (instance !== seenInstance) {
    setSeenInstance(instance);
    setShown(wasShown(instance));
  }

  useEffect(() => {
    if (playing) return;
    let stale = false;
    areSchematicsShown(instance)
      .then((answer) => {
        if (stale) return;
        store(instance, answer);
        setShown(answer);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [instance, playing]);

  return shown;
}

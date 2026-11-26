import { useEffect, useState } from "react";
import { loadSheet } from "@/lib/skin-model/sheets";

interface Held {
  url: string;
  sheet: HTMLCanvasElement;
}

export function useSkinSheet(url: string | null): HTMLCanvasElement | null {
  const [held, setHeld] = useState<Held | null>(null);

  useEffect(() => {
    if (!url) return;
    let current = true;
    loadSheet(url)
      .then((sheet) => {
        if (current) setHeld({ url, sheet });
      })
      .catch(() => undefined);
    return () => {
      current = false;
    };
  }, [url]);

  return held && held.url === url ? held.sheet : null;
}

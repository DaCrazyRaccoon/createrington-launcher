import { useEffect, useRef, useState } from "react";
import {
  getParallelDownloads,
  setParallelDownloads,
  type ParallelDownloadsSetting,
} from "@/lib/launcher";

export interface ParallelDownloads {
  setting: ParallelDownloadsSetting | null;
  move: (count: number) => void;
  choose: (count: number) => void;
}

export function useParallelDownloads(): ParallelDownloads {
  const [setting, setSetting] = useState<ParallelDownloadsSetting | null>(null);
  const stored = useRef<ParallelDownloadsSetting | null>(null);
  const wanted = useRef<ParallelDownloadsSetting | null>(null);
  const request = useRef(0);

  useEffect(() => {
    const current = ++request.current;
    const show = (loaded: ParallelDownloadsSetting | null) => {
      if (current !== request.current) return;
      stored.current = loaded;
      wanted.current = loaded;
      setSetting(loaded);
    };
    getParallelDownloads()
      .then(show)
      .catch(() => show(null));
  }, []);

  return {
    setting,
    move(count) {
      setSetting((now) => now && { ...now, count });
    },
    choose(count) {
      if (wanted.current?.count === count) return;
      const current = ++request.current;
      wanted.current = wanted.current && { ...wanted.current, count };
      const show = (answer: ParallelDownloadsSetting | null) => {
        if (current !== request.current) return;
        const known = answer ?? stored.current;
        stored.current = known;
        wanted.current = known;
        setSetting(known);
      };
      setParallelDownloads(count)
        .then(show)
        .catch(() =>
          getParallelDownloads()
            .then(show)
            .catch(() => show(null)),
        );
    },
  };
}

import { useEffect, useRef } from "react";
import { announce, shouldSpeak, spokenLine, type Heard } from "@/lib/announce";

export function useProgressAnnouncement(
  stage: string | null,
  share: number | null = null,
): void {
  const heard = useRef<Heard | null>(null);

  useEffect(() => {
    if (stage === null) {
      heard.current = null;
      return;
    }
    const now = Date.now();
    if (!shouldSpeak(heard.current, stage, share, now)) return;
    heard.current = { stage, share, at: now };
    announce(spokenLine(stage, share));
  }, [stage, share]);
}

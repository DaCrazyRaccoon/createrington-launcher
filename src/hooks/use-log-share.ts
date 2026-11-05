import { useState } from "react";
import { shareGameLog } from "@/lib/logs";
import { useShare, type Share, type ShareState } from "@/hooks/use-share";

export type LogShareState = ShareState;
export type LogShare = Share;

export function useLogShare(instance: string, playing: boolean): LogShare {
  const share = useShare(() => shareGameLog(instance));
  const [wasPlaying, setWasPlaying] = useState(playing);
  const [shown, setShown] = useState(instance);

  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    if (playing) share.reset();
  }
  if (instance !== shown) {
    setShown(instance);
    share.reset();
  }

  return share;
}

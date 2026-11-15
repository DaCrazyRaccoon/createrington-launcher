import { useCallback, useEffect, useRef, useState } from "react";
import {
  copyScreenshot,
  deleteScreenshot,
  listScreenshots,
  openScreenshotsFolder,
  revealScreenshot,
  type ScreenshotRow,
} from "@/lib/screenshots";
import { showFailure } from "@/lib/toasts";

export interface Screenshots {
  rows: ScreenshotRow[] | null;
  failed: boolean;
  retry: () => void;
  remove: (name: string) => Promise<boolean>;
  copy: (name: string) => Promise<boolean>;
  reveal: (name: string) => void;
  openFolder: () => void;
}

export function useScreenshots(
  instance: string,
  active: boolean,
  playing: boolean,
): Screenshots {
  const [rows, setRows] = useState<ScreenshotRow[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [round, setRound] = useState(0);
  const generation = useRef(0);

  const [wasPlaying, setWasPlaying] = useState(playing);
  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    if (!playing) setRound(round + 1);
  }
  const [seenInstance, setSeenInstance] = useState(instance);
  if (instance !== seenInstance) {
    setSeenInstance(instance);
    setRows(null);
    setFailed(false);
  }

  useEffect(() => {
    const of = ++generation.current;
    if (!active) return;
    listScreenshots(instance)
      .then((listed) => {
        if (of !== generation.current) return;
        setRows(listed);
        setFailed(false);
      })
      .catch(() => {
        if (of !== generation.current) return;
        setFailed(true);
      });
  }, [instance, active, round]);

  const retry = useCallback(() => {
    setFailed(false);
    setRound((now) => now + 1);
  }, []);

  return {
    rows,
    failed,
    retry,
    async remove(name) {
      try {
        await deleteScreenshot(instance, name);
      } catch (error) {
        showFailure(error);
        return false;
      }
      setRows((now) => now?.filter((row) => row.name !== name) ?? now);
      return true;
    },
    async copy(name) {
      try {
        await copyScreenshot(instance, name);
        return true;
      } catch (error) {
        showFailure(error);
        return false;
      }
    },
    reveal(name) {
      revealScreenshot(instance, name).catch(showFailure);
    },
    openFolder() {
      openScreenshotsFolder(instance).catch(showFailure);
    },
  };
}

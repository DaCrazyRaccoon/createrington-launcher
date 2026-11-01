import { useEffect, useRef, useState } from "react";
import {
  onLaunchRequest,
  takeLaunchRequest,
  type LaunchRequest,
} from "@/lib/shortcuts";
import { showWindow } from "@/lib/window";

interface LaunchRequestOptions {
  ready: boolean;
  needsPlayer: boolean;
  onLaunch: (request: LaunchRequest) => void;
}

export function useLaunchRequest({
  ready,
  needsPlayer,
  onLaunch,
}: LaunchRequestOptions): void {
  const [waiting, setWaiting] = useState<LaunchRequest | null>(null);
  const handled = useRef<LaunchRequest | null>(null);
  const launch = useRef(onLaunch);

  useEffect(() => {
    launch.current = onLaunch;
  });

  useEffect(() => {
    const take = () => {
      takeLaunchRequest()
        .then((taken) => {
          if (taken) setWaiting(taken);
        })
        .catch(() => undefined);
    };
    take();
    return onLaunchRequest(take);
  }, []);

  useEffect(() => {
    if (waiting === null || handled.current === waiting) return;
    if (ready) {
      handled.current = waiting;
      launch.current(waiting);
    } else if (needsPlayer) {
      showWindow().catch(() => undefined);
    }
  }, [ready, needsPlayer, waiting]);
}

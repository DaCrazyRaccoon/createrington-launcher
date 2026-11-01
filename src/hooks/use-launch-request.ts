import { useEffect, useRef, useState } from "react";
import {
  onLaunchRequest,
  takeLaunchRequest,
  type LaunchRequest,
} from "@/lib/shortcuts";

export function useLaunchRequest(
  ready: boolean,
  onLaunch: (request: LaunchRequest) => void,
): void {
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
    if (!ready || waiting === null || handled.current === waiting) return;
    handled.current = waiting;
    launch.current(waiting);
  }, [ready, waiting]);
}

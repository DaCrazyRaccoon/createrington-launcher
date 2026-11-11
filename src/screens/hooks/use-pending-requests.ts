import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Page } from "@/hooks/use-navigation";
import { runsAtOnce, type OpenIntent } from "@/lib/mainAction";
import type { LaunchRequest } from "@/lib/shortcuts";
import { showFailure } from "@/lib/toasts";
import { showWindow } from "@/lib/window";

export interface PendingJoin {
  instance: string;
  server: string;
}

export interface PendingRun {
  instance: string;
  intent: Exclude<OpenIntent, "open">;
}

type QuietStage = "starting" | "installing" | "playing";

const ANOTHER_GAME = {
  kind: "game-running",
  message: "Another instance is being played.",
};

interface PendingRequestsInput {
  instance: string;
  action: MainAction;
  latest: RefObject<MainAction | null>;
  playing: string | null;
  go: (page: Page) => void;
  pendingJoin: PendingJoin | null;
  pendingRun: PendingRun | null;
  pendingLaunch: LaunchRequest | null;
  onLaunched: () => void;
  onReady: (ready: boolean) => void;
  onJoined: () => void;
  onRan: () => void;
}

export function usePendingRequests({
  instance,
  action,
  latest,
  playing,
  go,
  pendingJoin,
  pendingRun,
  pendingLaunch,
  onLaunched,
  onReady,
  onJoined,
  onRan,
}: PendingRequestsInput) {
  const quietLaunch = useRef<QuietStage | null>(null);

  const runHere =
    pendingRun?.instance === instance &&
    action.settled &&
    action.checked &&
    !action.busy;
  const runsNow =
    runHere &&
    pendingRun !== null &&
    runsAtOnce(pendingRun.intent, action.action);
  useEffect(() => {
    if (!runHere) return;
    onRan();
    if (runsNow) latest.current?.run();
  }, [runHere, runsNow, onRan, latest]);

  useLayoutEffect(() => {
    if (!action.ready) return;
    onReady(true);
    return () => onReady(false);
  }, [action.ready, onReady]);

  const joinHere =
    pendingJoin?.instance === instance && action.settled && !action.busy
      ? pendingJoin.server
      : null;
  useEffect(() => {
    if (joinHere === null) return;
    onJoined();
    latest.current?.join(joinHere);
  }, [joinHere, onJoined, latest]);

  const launchHere =
    pendingLaunch?.instance === instance &&
    action.settled &&
    action.checked &&
    (action.playing || !action.busy);
  const launchStarts = launchHere && !action.playing && playing === null;
  const launchBlocked = launchHere && !action.playing && playing !== null;
  const launchServer = pendingLaunch?.server ?? null;
  const launchWorld = pendingLaunch?.world ?? null;
  const launchCheckFailed =
    pendingLaunch?.instance === instance &&
    action.settled &&
    !action.checked &&
    !action.busy &&
    action.outcome?.kind === "failed";

  useEffect(() => {
    if (!launchCheckFailed) return;
    onLaunched();
    go("overview");
    showWindow().catch(() => undefined);
  }, [launchCheckFailed, onLaunched, go]);

  useEffect(() => {
    const stage = quietLaunch.current;
    if (stage === null) return;
    if (action.playing) {
      quietLaunch.current = "playing";
      return;
    }
    if (action.busy) {
      quietLaunch.current = "installing";
      return;
    }
    quietLaunch.current = null;
    if (stage === "playing" && action.outcome === null) return;
    showWindow().catch(() => undefined);
  });

  useEffect(() => {
    if (!launchHere) return;
    onLaunched();
    go("overview");
    if (launchStarts) {
      quietLaunch.current = "starting";
      latest.current?.launch(launchServer, launchWorld);
    } else if (launchBlocked) {
      showFailure(ANOTHER_GAME);
      showWindow().catch(() => undefined);
    }
  }, [
    launchHere,
    launchStarts,
    launchBlocked,
    launchServer,
    launchWorld,
    onLaunched,
    go,
    latest,
  ]);
}

import { t } from "@lingui/core/macro";
import { useEffect, useLayoutEffect, useRef } from "react";
import type { Page } from "@/hooks/use-navigation";
import { runsAtOnce, type OpenIntent } from "@/lib/main-action";
import type { LaunchRequest } from "@/lib/shortcuts";
import { showFailure } from "@/components/toasts/show";
import { showWindow } from "@/lib/window";
import type { OwnedInstanceState } from "@/screens/hooks/use-instance-state";

export type Pending =
  | { kind: "join"; instance: string; server: string }
  | { kind: "run"; instance: string; intent: Exclude<OpenIntent, "open"> }
  | ({ kind: "launch" } & LaunchRequest);

type QuietStage = "starting" | "installing" | "playing";

function anotherGameRunning() {
  return { kind: "game-running", message: t`Another instance is running.` };
}

interface PendingRequestsInput {
  state: OwnedInstanceState;
  go: (page: Page) => void;
  pending: Pending | null;
  onPendingDone: (done: Pending) => void;
  onReady: (ready: boolean) => void;
}

export function usePendingRequests({
  state,
  go,
  pending,
  onPendingDone,
  onReady,
}: PendingRequestsInput) {
  const { action, latest } = state;
  const instance = state.instance.id;
  const playing = state.library.playing;
  const quietLaunch = useRef<QuietStage | null>(null);
  const here = pending?.instance === instance ? pending : null;
  const run = here?.kind === "run" ? here : null;
  const join = here?.kind === "join" ? here : null;
  const launch = here?.kind === "launch" ? here : null;

  const runHere =
    run !== null && action.settled && action.checked && !action.busy;
  const runsNow = runHere && runsAtOnce(run.intent, action.action);
  useEffect(() => {
    if (!runHere) return;
    onPendingDone(run);
    if (runsNow) latest.current?.run();
  }, [runHere, runsNow, run, onPendingDone, latest]);

  useLayoutEffect(() => {
    if (!action.ready) return;
    onReady(true);
    return () => onReady(false);
  }, [action.ready, onReady]);

  const joinHere = join !== null && action.settled && !action.busy;
  useEffect(() => {
    if (!joinHere) return;
    onPendingDone(join);
    latest.current?.join(join.server);
  }, [joinHere, join, onPendingDone, latest]);

  const launchHere =
    launch !== null &&
    action.settled &&
    action.checked &&
    (action.playing || !action.busy);
  const launchStarts = launchHere && !action.playing && playing === null;
  const launchBlocked = launchHere && !action.playing && playing !== null;
  const launchCheckFailed =
    launch !== null &&
    action.settled &&
    !action.checked &&
    !action.busy &&
    action.outcome?.kind === "failed";

  useEffect(() => {
    if (!launchCheckFailed) return;
    onPendingDone(launch);
    go("overview");
    showWindow().catch(() => undefined);
  }, [launchCheckFailed, launch, onPendingDone, go]);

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
    onPendingDone(launch);
    go("overview");
    if (launchStarts) {
      quietLaunch.current = "starting";
      latest.current?.launch(launch.server, launch.world);
    } else if (launchBlocked) {
      showFailure(anotherGameRunning());
      showWindow().catch(() => undefined);
    }
  }, [
    launchHere,
    launchStarts,
    launchBlocked,
    launch,
    onPendingDone,
    go,
    latest,
  ]);
}

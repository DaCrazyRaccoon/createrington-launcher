import { useCallback, useEffect, useRef, useState } from "react";
import type { AuthFailure } from "../lib/auth";
import { isFailure } from "../lib/failure";
import { isGameRunning, startGame, type GameFailure } from "../lib/game";
import {
  getInstallStatus,
  getPackState,
  repairInstall,
  startInstall,
  type PackAction,
  type PackState,
} from "../lib/install";
import {
  actionOf,
  buttonLabel,
  installProgress,
  packLine,
  summary,
  type Activity,
  type InstallProgress,
  type Outcome,
  type PackLine,
  type Retry,
} from "../lib/mainAction";

export interface MainAction {
  ready: boolean;
  action: PackAction;
  label: string;
  summary: string;
  line: PackLine;
  progress: InstallProgress | null;
  busy: boolean;
  playing: boolean;
  outcome: Outcome | null;
  run: () => void;
  repair: () => void;
  retry: () => void;
}

const IDLE: Activity = { status: "idle" };
const INSTALL_STATUS_INTERVAL_MS = 250;
const GAME_STATUS_INTERVAL_MS = 2000;

const UNKNOWN_FAILURES: Record<Retry, string> = {
  action: "The game could not be started.",
  repair: "The game files could not be checked.",
  check: "The modpack could not be checked.",
};

export function useMainAction(
  onRefused: (error: AuthFailure) => void,
): MainAction {
  const [pack, setPack] = useState<PackState | null>(null);
  const [ready, setReady] = useState(false);
  const [activity, setActivity] = useState<Activity>(IDLE);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const refused = useRef(onRefused);

  useEffect(() => {
    refused.current = onRefused;
  });

  const fail = useCallback((error: unknown, retry: Retry) => {
    const started = retry !== "check";
    if (!isFailure<GameFailure>(error)) {
      if (started) setActivity(IDLE);
      setOutcome({ kind: "failed", message: UNKNOWN_FAILURES[retry], retry });
      return;
    }
    if (error.kind === "in-progress" && started) {
      setActivity({ status: "installing", current: null, joined: true });
      return;
    }
    if (error.kind === "already-running" && started) {
      setActivity({ status: "playing", joined: true });
      return;
    }
    if (started) setActivity(IDLE);
    if (error.kind === "not-a-member" || error.kind === "banned") {
      refused.current({ kind: error.kind, message: error.message });
    } else if (error.kind === "signed-out") {
      refused.current({ kind: "session-expired", message: error.message });
    } else {
      setOutcome({ kind: "failed", message: error.message, retry });
    }
  }, []);

  const check = useCallback(
    () =>
      getPackState()
        .then(setPack)
        .catch((error: unknown) => fail(error, "check"))
        .finally(() => setReady(true)),
    [fail],
  );

  useEffect(() => {
    getInstallStatus()
      .then((current) => {
        if (current.running) {
          setActivity({ status: "installing", current, joined: true });
        }
      })
      .catch(() => undefined);
    isGameRunning()
      .then((running) => {
        if (running) setActivity({ status: "playing", joined: true });
      })
      .catch(() => undefined);
    void check();
  }, [check]);

  const installing = activity.status === "installing";
  const joinedInstall = installing && activity.joined;
  useEffect(() => {
    if (!installing) return;
    const timer = setInterval(() => {
      getInstallStatus()
        .then((current) => {
          if (joinedInstall && !current.running) {
            setActivity(IDLE);
            void check();
            return;
          }
          setActivity((now) =>
            now.status === "installing" ? { ...now, current } : now,
          );
        })
        .catch(() => undefined);
    }, INSTALL_STATUS_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [installing, joinedInstall, check]);

  const joinedGame = activity.status === "playing" && activity.joined;
  useEffect(() => {
    if (!joinedGame) return;
    const timer = setInterval(() => {
      isGameRunning()
        .then((running) => {
          if (!running) setActivity(IDLE);
        })
        .catch(() => undefined);
    }, GAME_STATUS_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [joinedGame]);

  function run() {
    const action = actionOf(pack);
    setOutcome(null);
    setActivity({ status: "installing", current: null, joined: false });
    startInstall()
      .then(() => {
        void check();
        if (action !== "play") {
          setActivity(IDLE);
          return undefined;
        }
        setActivity({ status: "playing", joined: false });
        return startGame().then((exit) => {
          setActivity(IDLE);
          if (exit.crashed) setOutcome({ kind: "crashed" });
        });
      })
      .catch((error: unknown) => fail(error, "action"));
  }

  function repair() {
    setOutcome(null);
    setActivity({ status: "installing", current: null, joined: false });
    repairInstall()
      .then(() => {
        setActivity(IDLE);
        void check();
      })
      .catch((error: unknown) => fail(error, "repair"));
  }

  function retry() {
    if (outcome?.kind !== "failed") return;
    if (outcome.retry === "action") run();
    else if (outcome.retry === "repair") repair();
    else {
      setOutcome(null);
      void check();
    }
  }

  return {
    ready,
    action: actionOf(pack),
    label: buttonLabel(activity, pack),
    summary: summary(activity, pack),
    line: packLine(activity, pack),
    progress: installProgress(activity),
    busy: activity.status !== "idle",
    playing: activity.status === "playing",
    outcome,
    run,
    repair,
    retry,
  };
}

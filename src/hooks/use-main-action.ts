import { useCallback, useEffect, useRef, useState } from "react";
import type { AuthFailure } from "../lib/auth";
import { isFailure } from "../lib/failure";
import { isGameRunning, startGame, type GameFailure } from "../lib/game";
import {
  cancelInstall,
  getInstallStatus,
  getPackState,
  installNewest,
  installRelease,
  removePack,
  repairInstall,
  startInstall,
  type PackAction,
  type PackState,
} from "../lib/install";
import {
  actionOf,
  buttonLabel,
  canCancel,
  installProgress,
  isWorking,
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
  installed: string | null;
  latest: string | null;
  kept: boolean;
  label: string;
  summary: string;
  line: PackLine;
  progress: InstallProgress | null;
  busy: boolean;
  working: boolean;
  cancellable: boolean;
  playing: boolean;
  removals: number;
  outcome: Outcome | null;
  run: () => void;
  install: (version: string) => void;
  update: () => void;
  repair: () => void;
  remove: () => void;
  cancel: () => void;
  retry: () => void;
}

const IDLE: Activity = { status: "idle" };
const INSTALL_STATUS_INTERVAL_MS = 250;
const GAME_STATUS_INTERVAL_MS = 2000;

const UNKNOWN_FAILURES: Record<Retry, string> = {
  action: "The game could not be started.",
  release: "The release could not be installed.",
  repair: "The game files could not be checked.",
  remove: "The modpack could not be removed.",
  check: "The modpack could not be checked.",
};

export function useMainAction(
  appReachable: boolean,
  onRefused: (error: AuthFailure) => void,
): MainAction {
  const [pack, setPack] = useState<PackState | null>(null);
  const [ready, setReady] = useState(false);
  const [activity, setActivity] = useState<Activity>(IDLE);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [removals, setRemovals] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const refused = useRef(onRefused);

  useEffect(() => {
    refused.current = onRefused;
  });

  const fail = useCallback((error: unknown, retry: Retry) => {
    const started = retry !== "check";
    const partlyRemoved =
      isFailure<GameFailure>(error) && error.kind === "remove";
    const again = retry === "remove" && !partlyRemoved ? "check" : retry;
    if (!isFailure<GameFailure>(error)) {
      if (started) setActivity(IDLE);
      setOutcome({
        kind: "failed",
        message: UNKNOWN_FAILURES[retry],
        retry: again,
      });
      return;
    }
    if (error.kind === "in-progress" && started) {
      setActivity({
        status: "installing",
        purpose: null,
        current: null,
        joined: true,
        watchedMs: 0,
      });
      return;
    }
    if (error.kind === "already-running" && started) {
      setActivity({ status: "playing", joined: true });
      return;
    }
    if (error.kind === "cancelled" && started) {
      setActivity(IDLE);
      return;
    }
    if (started) setActivity(IDLE);
    if (error.kind === "not-a-member" || error.kind === "banned") {
      refused.current({ kind: error.kind, message: error.message });
    } else if (error.kind === "signed-out") {
      refused.current({ kind: "session-expired", message: error.message });
    } else {
      setOutcome({ kind: "failed", message: error.message, retry: again });
    }
  }, []);

  const check = useCallback(
    () =>
      getPackState(appReachable)
        .then(setPack)
        .catch((error: unknown) => fail(error, "check"))
        .finally(() => setReady(true)),
    [appReachable, fail],
  );

  useEffect(() => {
    getInstallStatus()
      .then((current) => {
        if (current.running) {
          setActivity({
            status: "installing",
            purpose: null,
            current,
            joined: true,
            watchedMs: 0,
          });
        }
      })
      .catch(() => undefined);
    isGameRunning()
      .then((running) => {
        if (running) setActivity({ status: "playing", joined: true });
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    void check();
  }, [check]);

  const installing = activity.status === "installing";
  const joinedInstall = installing && activity.joined;
  useEffect(() => {
    if (!installing) return;
    let finished = false;
    const timer = setInterval(() => {
      getInstallStatus()
        .then((current) => {
          if (finished) return;
          if (joinedInstall && !current.running) {
            finished = true;
            clearInterval(timer);
            void check().then(() => setActivity(IDLE));
            return;
          }
          setActivity((now) =>
            now.status === "installing"
              ? {
                  ...now,
                  current,
                  watchedMs: now.watchedMs + INSTALL_STATUS_INTERVAL_MS,
                }
              : now,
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
    setActivity({
      status: "installing",
      purpose: action,
      current: null,
      joined: false,
      watchedMs: 0,
    });
    startInstall()
      .then(() => {
        if (action !== "play") return check().then(() => setActivity(IDLE));
        void check();
        setActivity({ status: "playing", joined: false });
        return startGame().then((exit) => {
          setActivity(IDLE);
          if (exit.crashed) {
            setOutcome({ kind: "crashed", code: exit.code, cause: exit.cause });
          }
        });
      })
      .catch((error: unknown) => fail(error, "action"));
  }

  function pick(version: string | null) {
    setPicked(version);
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose: version === null && pack?.installed ? "update" : "install",
      current: null,
      joined: false,
      watchedMs: 0,
    });
    (version === null ? installNewest() : installRelease(version))
      .then(() => check())
      .then(() => setActivity(IDLE))
      .catch((error: unknown) => check().then(() => fail(error, "release")));
  }

  function repair() {
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose: "repair",
      current: null,
      joined: false,
      watchedMs: 0,
    });
    repairInstall()
      .then(() => check())
      .then(() => setActivity(IDLE))
      .catch((error: unknown) => fail(error, "repair"));
  }

  function remove() {
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose: "remove",
      current: null,
      joined: false,
      watchedMs: 0,
    });
    removePack()
      .then(() => check())
      .then(() => setActivity(IDLE))
      .catch((error: unknown) => check().then(() => fail(error, "remove")))
      .finally(() => setRemovals((count) => count + 1));
  }

  function cancel() {
    cancelInstall().catch(() => undefined);
  }

  function retry() {
    if (outcome?.kind !== "failed") return;
    if (outcome.retry === "action") run();
    else if (outcome.retry === "release") pick(picked);
    else if (outcome.retry === "repair") repair();
    else if (outcome.retry === "remove") remove();
    else {
      setOutcome(null);
      void check();
    }
  }

  return {
    ready,
    action: actionOf(pack),
    installed: pack?.installed ?? null,
    latest: pack?.latest ?? null,
    kept: pack?.kept ?? false,
    label: buttonLabel(activity, pack),
    summary: summary(activity, pack),
    line: packLine(activity, pack),
    progress: installProgress(activity),
    busy: activity.status !== "idle",
    working: isWorking(activity),
    cancellable: canCancel(activity),
    playing: activity.status === "playing",
    removals,
    outcome,
    run,
    install: pick,
    update: () => pick(null),
    repair,
    remove,
    cancel,
    retry,
  };
}

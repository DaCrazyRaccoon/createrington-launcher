import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useLatest } from "@/hooks/use-latest";
import type { AuthFailure, Membership } from "@/lib/auth";
import { onBackingUp, type BackupsMade } from "@/lib/backups";
import { isGameRunning, onRunningGame, startGame } from "@/lib/game";
import {
  cancelInstall,
  getInstallStatus,
  getPackState,
  installNewest,
  installRelease,
  onInstallStatus,
  removePack,
  repairInstall,
  startInstall,
  type InstallOutcome,
  type InstallStatus,
  type PackAction,
  type PackState,
  type ReleaseGame,
} from "@/lib/install";
import { isInTurn } from "@/lib/instances";
import { openApplyPage } from "@/lib/launcher";
import {
  IDLE,
  actionOf,
  afterFailure,
  buttonLabel,
  canCancel,
  finishedOf,
  installProgress,
  installing,
  isWorking,
  locksContent,
  playing,
  refusalOf,
  replacedNames,
  retryOf,
  settled,
  shownStatusOf,
  summary,
  type Activity,
  type Finished,
  type InstallProgress,
  type Outcome,
  type Ran,
  type Refusal,
  type Retry,
} from "@/lib/main-action";
import { showFailure } from "@/components/toasts/show";

export interface MainActionInput {
  instance: string;
  ours: boolean;
  membership: Membership;
  askApp: boolean;
  onRefused: (error: AuthFailure) => void;
  onGone: (instance: string) => Promise<void>;
  onFinished: (finished: Finished) => void;
  onBackedUp: (made: BackupsMade) => void;
  onDescribed: () => void;
}

export interface MainAction {
  ready: boolean;
  settled: boolean;
  checked: boolean;
  action: PackAction;
  refusal: Refusal;
  installed: string | null;
  latest: string | null;
  behind: boolean;
  game: ReleaseGame | null;
  label: string;
  summary: string;
  progress: InstallProgress | null;
  busy: boolean;
  working: boolean;
  cancellable: boolean;
  playing: boolean;
  backingUp: boolean;
  contentLocked: boolean;
  removals: number;
  outcome: Outcome | null;
  run: () => void;
  launch: (server: string | null, world: string | null) => void;
  playWorld: (folder: string) => void;
  join: (server: string) => void;
  install: (version: string) => void;
  update: () => void;
  repair: () => void;
  remove: () => void;
  cancel: () => void;
  retry: () => void;
  joinContent: () => void;
}

type StillOpen = () => boolean;

interface Start {
  world: string | null;
  server: string | null;
  playsAfterInstall: boolean;
  quiet: boolean;
}

const NOTHING_STARTED: Start = {
  world: null,
  server: null,
  playsAfterInstall: false,
  quiet: false,
};
const INSTALL_RECHECK_MS = 1000;
const CONTENT_CLAIM_GRACE_MS = 10_000;

const RUNS: Record<Ran, { retry: Retry; rechecks: boolean }> = {
  install: { retry: "release", rechecks: true },
  update: { retry: "release", rechecks: true },
  repair: { retry: "repair", rechecks: false },
  remove: { retry: "remove", rechecks: true },
};

function tellInstanceStays(outcome: InstallOutcome | null) {
  if (outcome?.instanceStays !== undefined) showFailure(outcome.instanceStays);
}

export function useMainAction(input: MainActionInput): MainAction {
  const { instance, ours, membership, askApp } = input;
  const [pack, setPack] = useState<PackState | null>(null);
  const [ready, setReady] = useState(false);
  const [activity, setActivity] = useState<Activity>(IDLE);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [removals, setRemovals] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const [lookedAt, setLookedAt] = useState<string | null>(null);
  const [checkedFor, setCheckedFor] = useState<string | null>(null);
  const [shown, setShown] = useState(instance);
  const latest = useLatest(input);
  const latestActivity = useLatest(activity);
  const startedWith = useRef<Start>(NOTHING_STARTED);
  const openings = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setPack(null);
    setActivity(IDLE);
    setOutcome(null);
    setPicked(null);
  }

  useLayoutEffect(() => {
    openings.current += 1;
  }, [instance]);

  const watchOpening = useCallback((): StillOpen => {
    const mine = openings.current;
    return () => openings.current === mine;
  }, []);

  const fail = useCallback(
    (error: unknown, retry: Retry, isStillOpen: StillOpen) => {
      const after = afterFailure(error, retry);
      if (after.refused) latest.current.onRefused(after.refused);
      if (!isStillOpen()) return;
      if (after.activity) setActivity(after.activity);
      if (after.outcome) setOutcome(after.outcome);
    },
    [latest],
  );

  const check = useCallback(
    (isStillOpen: StillOpen) =>
      getPackState(instance, askApp)
        .then((state) => {
          if (state.latest !== null) latest.current.onDescribed();
          if (!isStillOpen()) return state;
          setPack(state);
          setCheckedFor(instance);
          return state;
        })
        .catch((error: unknown) => {
          fail(error, "check", isStillOpen);
          return null;
        })
        .finally(() => setReady(true)),
    [instance, askApp, fail, latest],
  );
  const recheck = useCallback(
    (isStillOpen: StillOpen) =>
      isStillOpen() ? check(isStillOpen) : Promise.resolve(null),
    [check],
  );
  const settle = useCallback(
    (isStillOpen: StillOpen) =>
      getPackState(instance, false)
        .then((state) => {
          if (isStillOpen()) setPack((before) => settled(state, before));
          return state;
        })
        .catch(() => null),
    [instance],
  );

  useEffect(() => {
    let stale = false;
    void Promise.all([
      getInstallStatus(instance).catch(() => null),
      isGameRunning(instance).catch(() => false),
    ]).then(([current, running]) => {
      if (stale) return;
      if (current?.running) setActivity(installing(null, true, current));
      if (running) setActivity(playing(true));
      setLookedAt(instance);
    });
    return () => {
      stale = true;
    };
  }, [instance]);

  useEffect(() => {
    void check(watchOpening());
  }, [check, watchOpening]);

  const idle = activity.status === "idle";
  useEffect(() => {
    if (!idle) return;
    const onFocus = () => void check(watchOpening());
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [idle, check, watchOpening]);

  const isInstalling = activity.status === "installing";
  const joinedInstall = isInstalling && activity.joined;
  useEffect(() => {
    if (!isInstalling) return;
    let finished = false;
    let rechecks = 0;
    const before = latestActivity.current;
    const watchedBefore = before.status === "installing" ? before.watchedMs : 0;
    const startedAt = Date.now();
    const isStillOpen = watchOpening();
    const apply = (current: InstallStatus) => {
      if (finished) return;
      const watchedMs =
        watchedBefore +
        Math.max(Date.now() - startedAt, rechecks * INSTALL_RECHECK_MS);
      const now = latestActivity.current;
      const awaitingClaim =
        now.status === "installing" &&
        now.purpose === "content" &&
        now.current?.running !== true &&
        watchedMs < CONTENT_CLAIM_GRACE_MS;
      const waiting = awaitingClaim || isInTurn(instance);
      const ended = joinedInstall && !current.running;
      if (ended && waiting) {
        setActivity((state) =>
          state.status === "installing" ? { ...state, watchedMs } : state,
        );
        return;
      }
      setActivity((state) =>
        state.status === "installing"
          ? {
              ...state,
              current: shownStatusOf(state.current, current),
              watchedMs,
            }
          : state,
      );
      if (!ended) return;
      finished = true;
      void settle(isStillOpen).then(() => {
        if (!isStillOpen()) return;
        setActivity(IDLE);
        void check(isStillOpen);
      });
    };
    const stop = onInstallStatus(instance, apply);
    const timer = setInterval(() => {
      rechecks += 1;
      getInstallStatus(instance)
        .then(apply)
        .catch(() => undefined);
    }, INSTALL_RECHECK_MS);
    return () => {
      finished = true;
      stop();
      clearInterval(timer);
    };
  }, [
    instance,
    isInstalling,
    joinedInstall,
    check,
    settle,
    watchOpening,
    latestActivity,
  ]);

  const isPlaying = activity.status === "playing";
  useEffect(() => {
    if (!isPlaying) return;
    return onBackingUp(instance, () =>
      setActivity((now) =>
        now.status === "playing" ? { ...now, backingUp: true } : now,
      ),
    );
  }, [instance, isPlaying]);

  const joinedGame = activity.status === "playing" && activity.joined;
  useEffect(() => {
    if (!joinedGame) return;
    return onRunningGame((running) => {
      if (running !== instance) setActivity(IDLE);
    });
  }, [instance, joinedGame]);

  function play(isStillOpen: StillOpen, { server, world, quiet }: Start) {
    if (isStillOpen()) setActivity(playing(false));
    const report = latest.current.onBackedUp;
    return startGame(instance, server, world, quiet).then((exit) => {
      if (exit.backups) report(exit.backups);
      if (!isStillOpen()) return;
      setActivity(IDLE);
      if (exit.end.kind === "crashed") {
        setOutcome(exit.end);
      } else if (exit.postExit) {
        setOutcome({ kind: "hook", failure: exit.postExit });
      }
    });
  }

  const refusal = refusalOf(ours, membership, actionOf(pack));

  function rest(isStillOpen: StillOpen) {
    if (!isStillOpen()) return;
    setActivity(IDLE);
    void check(isStillOpen);
  }

  function start(started: Start) {
    startedWith.current = started;
    if (refusal === "apply") {
      openApplyPage().catch(showFailure);
      return;
    }
    if (refusal === "banned") return;
    const action = actionOf(pack);
    const report = latest.current.onFinished;
    const isStillOpen = watchOpening();
    setOutcome(null);
    setActivity(installing(action, false));
    const verified: Promise<InstallOutcome | null> =
      action === "play"
        ? check(isStillOpen).then((state) =>
            state !== null && state.action === "play"
              ? startInstall(instance, false)
              : null,
          )
        : startInstall(instance);
    verified
      .then((outcome) => {
        if (outcome === null) {
          if (isStillOpen()) setActivity(IDLE);
          return;
        }
        tellInstanceStays(outcome);
        if (action !== "play") {
          return settle(isStillOpen).then((state) => {
            const finished = finishedOf(action, outcome, state);
            if (finished) report(finished);
            if (started.playsAfterInstall && state?.action === "play") {
              void recheck(isStillOpen);
              return play(isStillOpen, started);
            }
            rest(isStillOpen);
          });
        }
        void recheck(isStillOpen);
        const replaced = replacedNames(outcome);
        if (replaced.length > 0) {
          report({ purpose: "check", version: null, replaced });
        }
        return play(isStillOpen, started);
      })
      .catch((error: unknown) => fail(error, "action", isStillOpen));
  }

  function join(server: string) {
    const isStillOpen = watchOpening();
    startedWith.current = NOTHING_STARTED;
    setOutcome(null);
    play(isStillOpen, { ...NOTHING_STARTED, server }).catch((error: unknown) =>
      fail(error, "action", isStillOpen),
    );
  }

  function runInstall(
    purpose: Ran,
    command: () => Promise<InstallOutcome | null>,
  ) {
    const { retry, rechecks } = RUNS[purpose];
    const report = latest.current.onFinished;
    const isStillOpen = watchOpening();
    setOutcome(null);
    setActivity(installing(purpose, false));
    return command()
      .then((outcome) => {
        tellInstanceStays(outcome);
        return (outcome ? settle(isStillOpen) : Promise.resolve(null)).then(
          (state) => {
            const finished = finishedOf(purpose, outcome, state);
            if (finished) report(finished);
            if (outcome) rest(isStillOpen);
            else if (isStillOpen()) setActivity(IDLE);
          },
        );
      })
      .catch((error: unknown) =>
        (rechecks ? recheck(isStillOpen) : Promise.resolve(null)).then(() =>
          fail(error, retry, isStillOpen),
        ),
      );
  }

  function pick(version: string | null) {
    setPicked(version);
    void runInstall(
      version === null && pack?.installed ? "update" : "install",
      () =>
        version === null
          ? installNewest(instance)
          : installRelease(instance, version),
    );
  }

  function repair() {
    void runInstall("repair", () => repairInstall(instance));
  }

  function remove() {
    void runInstall("remove", () =>
      removePack(instance)
        .then(() => latest.current.onGone(instance))
        .then(() => null),
    ).finally(() => setRemovals((count) => count + 1));
  }

  function cancel() {
    cancelInstall(instance).catch(showFailure);
  }

  function joinContent() {
    if (activity.status === "idle") setActivity(installing("content", true));
  }

  function retry() {
    const again = retryOf(outcome);
    if (again === "action") start({ ...startedWith.current, quiet: false });
    else if (again === "release") pick(picked);
    else if (again === "repair") repair();
    else if (again === "remove") remove();
    else if (again === "check") {
      setOutcome(null);
      void check(watchOpening());
    }
  }

  return {
    ready,
    settled: lookedAt === instance,
    checked: checkedFor === instance,
    action: actionOf(pack),
    refusal,
    installed: pack?.installed ?? null,
    latest: pack?.latest ?? null,
    behind: pack?.behind ?? false,
    game: pack?.game ?? null,
    label: buttonLabel(activity, pack, refusal),
    summary: summary(activity, pack),
    progress: installProgress(activity),
    busy: activity.status !== "idle",
    working: isWorking(activity),
    cancellable: canCancel(activity),
    playing: activity.status === "playing",
    backingUp: activity.status === "playing" && activity.backingUp,
    contentLocked: locksContent(activity),
    removals,
    outcome,
    run: () => start(NOTHING_STARTED),
    launch: (server, world) =>
      start({ world, server, playsAfterInstall: true, quiet: true }),
    playWorld: (folder) => start({ ...NOTHING_STARTED, world: folder }),
    join,
    install: pick,
    update: () => pick(null),
    repair,
    remove,
    cancel,
    retry,
    joinContent,
  };
}

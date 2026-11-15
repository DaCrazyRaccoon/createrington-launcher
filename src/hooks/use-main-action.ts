import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { AuthFailure, Membership } from "@/lib/auth";
import { onBackingUp, type BackupsMade } from "@/lib/backups";
import { isFailure, retryAtOf } from "@/lib/failure";
import {
  isGameRunning,
  onRunningGame,
  startGame,
  type GameFailure,
} from "@/lib/game";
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
  type InstallFailure,
  type InstallOutcome,
  type InstallStatus,
  type ManualFile,
  type PackAction,
  type PackState,
  type ReleaseGame,
} from "@/lib/install";
import { isInTurn } from "@/lib/instances";
import { openApplyPage } from "@/lib/launcher";
import {
  actionOf,
  buttonLabel,
  canCancel,
  refusalOf,
  installProgress,
  isWorking,
  locksContent,
  settled,
  shownStatusOf,
  summary,
  type Activity,
  type Refusal,
  type Finished,
  type InstallProgress,
  type Outcome,
  type Retry,
} from "@/lib/mainAction";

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

const IDLE: Activity = { status: "idle" };
const NOTHING_STARTED: Start = {
  world: null,
  server: null,
  playsAfterInstall: false,
  quiet: false,
};
const INSTALL_RECHECK_MS = 1000;
const CONTENT_CLAIM_GRACE_MS = 10_000;

function replacedNames(outcome: InstallOutcome): string[] {
  return outcome.replaced.map((replaced) => replaced.name);
}

function manualFilesOf(error: unknown): ManualFile[] {
  return isFailure<InstallFailure>(error) && error.kind === "manual-files"
    ? (error.manual ?? [])
    : [];
}

const UNKNOWN_FAILURES: Record<Retry, string> = {
  action: "The game could not be started.",
  release: "The release could not be installed.",
  repair: "The game files could not be checked.",
  remove: "The instance could not be removed.",
  check: "The instance could not be checked.",
};

export function useMainAction(
  instance: string,
  ours: boolean,
  membership: Membership,
  askApp: boolean,
  onRefused: (error: AuthFailure) => void,
  onGone: (instance: string) => Promise<void>,
  onFinished: (finished: Finished) => void,
  onBackedUp: (made: BackupsMade) => void,
  onDescribed: () => void,
): MainAction {
  const [pack, setPack] = useState<PackState | null>(null);
  const [ready, setReady] = useState(false);
  const [activity, setActivity] = useState<Activity>(IDLE);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [removals, setRemovals] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const [lookedAt, setLookedAt] = useState<string | null>(null);
  const [checkedFor, setCheckedFor] = useState<string | null>(null);
  const [shown, setShown] = useState(instance);
  const refused = useRef(onRefused);
  const gone = useRef(onGone);
  const finished = useRef(onFinished);
  const backedUp = useRef(onBackedUp);
  const described = useRef(onDescribed);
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

  useEffect(() => {
    refused.current = onRefused;
    gone.current = onGone;
    finished.current = onFinished;
    backedUp.current = onBackedUp;
    described.current = onDescribed;
  });

  const fail = useCallback(
    (error: unknown, retry: Retry, isStillOpen: StillOpen) => {
      if (!isStillOpen()) {
        if (isFailure<GameFailure>(error) && error.kind === "signed-out") {
          refused.current({ kind: "session-expired", message: error.message });
        }
        return;
      }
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
          manual: [],
          retryAt: null,
        });
        return;
      }
      if (error.kind === "unknown-instance") {
        if (started) setActivity(IDLE);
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
        setActivity({ status: "playing", joined: true, backingUp: false });
        return;
      }
      if (error.kind === "cancelled" && started) {
        setActivity(IDLE);
        return;
      }
      if (started) setActivity(IDLE);
      if (error.kind === "signed-out") {
        refused.current({ kind: "session-expired", message: error.message });
      } else if (error.kind === "hook" && error.hook) {
        setOutcome({ kind: "hook", failure: error.hook });
      } else {
        setOutcome({
          kind: "failed",
          message: error.message,
          retry: again,
          manual: manualFilesOf(error),
          retryAt: retryAtOf(error),
        });
      }
    },
    [],
  );

  const check = useCallback(
    (isStillOpen: StillOpen) =>
      getPackState(instance, askApp)
        .then((state) => {
          if (state.latest !== null) described.current();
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
    [instance, askApp, fail],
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
      if (current?.running) {
        setActivity({
          status: "installing",
          purpose: null,
          current,
          joined: true,
          watchedMs: 0,
        });
      }
      if (running) {
        setActivity({ status: "playing", joined: true, backingUp: false });
      }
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

  const installing = activity.status === "installing";
  const joinedInstall = installing && activity.joined;
  const latestActivity = useRef(activity);
  useEffect(() => {
    latestActivity.current = activity;
  });
  useEffect(() => {
    if (!installing) return;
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
  }, [instance, installing, joinedInstall, check, settle, watchOpening]);

  const playing = activity.status === "playing";
  useEffect(() => {
    if (!playing) return;
    return onBackingUp(instance, () =>
      setActivity((now) =>
        now.status === "playing" ? { ...now, backingUp: true } : now,
      ),
    );
  }, [instance, playing]);

  const joinedGame = activity.status === "playing" && activity.joined;
  useEffect(() => {
    if (!joinedGame) return;
    return onRunningGame((running) => {
      if (running !== instance) setActivity(IDLE);
    });
  }, [instance, joinedGame]);

  function play(
    isStillOpen: StillOpen,
    server: string | null,
    world: string | null = null,
    quiet = false,
  ) {
    if (isStillOpen()) {
      setActivity({ status: "playing", joined: false, backingUp: false });
    }
    const report = backedUp.current;
    return startGame(instance, server, world, quiet).then((exit) => {
      if (exit.backups) report(exit.backups);
      if (!isStillOpen()) return;
      setActivity(IDLE);
      if (exit.crashed) {
        setOutcome({ kind: "crashed", code: exit.code, cause: exit.cause });
      } else if (exit.postExit) {
        setOutcome({ kind: "hook", failure: exit.postExit });
      }
    });
  }

  const refusal = refusalOf(ours, membership, actionOf(pack));

  function start({ world, server, playsAfterInstall, quiet }: Start) {
    startedWith.current = { world, server, playsAfterInstall, quiet };
    if (refusal === "apply") {
      openApplyPage().catch(() => undefined);
      return;
    }
    if (refusal === "banned") return;
    const action = actionOf(pack);
    const report = finished.current;
    const isStillOpen = watchOpening();
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose: action,
      current: null,
      joined: false,
      watchedMs: 0,
    });
    const started: Promise<InstallOutcome | null> =
      action === "play"
        ? check(isStillOpen).then((state) =>
            state !== null && state.action === "play"
              ? startInstall(instance, false)
              : null,
          )
        : startInstall(instance);
    started
      .then((outcome) => {
        if (outcome === null) {
          if (isStillOpen()) setActivity(IDLE);
          return;
        }
        const replaced = replacedNames(outcome);
        if (action !== "play") {
          return settle(isStillOpen).then((state) => {
            if (state) {
              report({ purpose: action, version: state.installed, replaced });
            }
            if (playsAfterInstall && state?.action === "play") {
              void recheck(isStillOpen);
              return play(isStillOpen, server, world, quiet);
            }
            if (!isStillOpen()) return;
            setActivity(IDLE);
            void check(isStillOpen);
          });
        }
        void recheck(isStillOpen);
        if (replaced.length > 0) {
          report({ purpose: "check", version: null, replaced });
        }
        return play(isStillOpen, server, world, quiet);
      })
      .catch((error: unknown) => fail(error, "action", isStillOpen));
  }

  function join(server: string) {
    const isStillOpen = watchOpening();
    startedWith.current = NOTHING_STARTED;
    setOutcome(null);
    play(isStillOpen, server).catch((error: unknown) =>
      fail(error, "action", isStillOpen),
    );
  }

  function pick(version: string | null) {
    const purpose = version === null && pack?.installed ? "update" : "install";
    const report = finished.current;
    const isStillOpen = watchOpening();
    setPicked(version);
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose,
      current: null,
      joined: false,
      watchedMs: 0,
    });
    (version === null
      ? installNewest(instance)
      : installRelease(instance, version)
    )
      .then((outcome) =>
        settle(isStillOpen).then((state) => {
          if (state) {
            report({
              purpose,
              version: state.installed,
              replaced: replacedNames(outcome),
            });
          }
          if (!isStillOpen()) return;
          setActivity(IDLE);
          void check(isStillOpen);
        }),
      )
      .catch((error: unknown) =>
        recheck(isStillOpen).then(() => fail(error, "release", isStillOpen)),
      );
  }

  function repair() {
    const report = finished.current;
    const isStillOpen = watchOpening();
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose: "repair",
      current: null,
      joined: false,
      watchedMs: 0,
    });
    repairInstall(instance)
      .then((outcome) =>
        settle(isStillOpen).then((state) => {
          if (state) {
            report({
              purpose: "repair",
              version: state.installed,
              replaced: replacedNames(outcome),
            });
          }
          if (!isStillOpen()) return;
          setActivity(IDLE);
          void check(isStillOpen);
        }),
      )
      .catch((error: unknown) => fail(error, "repair", isStillOpen));
  }

  function remove() {
    const report = finished.current;
    const isStillOpen = watchOpening();
    setOutcome(null);
    setActivity({
      status: "installing",
      purpose: "remove",
      current: null,
      joined: false,
      watchedMs: 0,
    });
    removePack(instance)
      .then(() => gone.current(instance))
      .then(() => {
        if (isStillOpen()) setActivity(IDLE);
        report({ purpose: "remove", version: null, replaced: [] });
      })
      .catch((error: unknown) =>
        recheck(isStillOpen).then(() => fail(error, "remove", isStillOpen)),
      )
      .finally(() => setRemovals((count) => count + 1));
  }

  function cancel() {
    cancelInstall(instance).catch(() => undefined);
  }

  function joinContent() {
    if (activity.status !== "idle") return;
    setActivity({
      status: "installing",
      purpose: "content",
      current: null,
      joined: true,
      watchedMs: 0,
    });
  }

  function retry() {
    if (outcome?.kind === "hook") {
      start({ ...startedWith.current, quiet: false });
      return;
    }
    if (outcome?.kind !== "failed") return;
    if (outcome.retry === "action") {
      start({ ...startedWith.current, quiet: false });
    } else if (outcome.retry === "release") pick(picked);
    else if (outcome.retry === "repair") repair();
    else if (outcome.retry === "remove") remove();
    else {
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

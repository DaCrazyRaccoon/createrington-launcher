import { useEffect, useRef, useState } from "react";
import { Button } from "@createrington/ui";
import { PlayerHead } from "./components/PlayerHead";
import {
  cancelSignIn,
  restoreSession,
  signIn,
  signOut,
  type AuthFailure,
  type Profile,
} from "./lib/auth";
import {
  getLauncherInfo,
  openApplyPage,
  type LauncherInfo,
} from "./lib/launcher";
import {
  getMemory,
  isGameRunning,
  setMemory,
  startGame,
  type GameFailure,
  type MemorySetting,
} from "./lib/game";
import {
  getInstallStatus,
  repairInstall,
  startInstall,
  type InstallStatus,
  type InstallStep,
} from "./lib/install";
import { openLogFolder } from "./lib/logs";
import { checkForUpdate, installUpdate } from "./lib/update";

type View =
  | { status: "loading" }
  | { status: "signed-out"; error: AuthFailure | null }
  | { status: "waiting" }
  | { status: "signed-in"; profile: Profile };

type Play =
  | { status: "idle" }
  | { status: "installing"; current: InstallStatus | null; joined: boolean }
  | { status: "playing"; joined: boolean }
  | { status: "crashed" }
  | { status: "failed"; message: string; action: Action };

type Action = "play" | "repair";

interface AvailableUpdate {
  version: string;
  installing: boolean;
  error: string | null;
}

const QUIET_FAILURES: AuthFailure["kind"][] = ["cancelled", "in-progress"];

const STEP_LABELS: Record<InstallStep, string> = {
  verify: "Checking the game files",
  java: "Downloading Java",
  minecraft: "Downloading Minecraft",
  loader: "Installing NeoForge",
  pack: "Downloading the modpack",
};

const UNKNOWN_FAILURES: Record<Action, string> = {
  play: "The game could not be started.",
  repair: "The game files could not be checked.",
};

const INSTALL_STATUS_INTERVAL_MS = 250;
const GAME_STATUS_INTERVAL_MS = 2000;
const BYTES_PER_MB = 1_000_000;
const MB_PER_GB = 1024;

function isFailure<T extends AuthFailure | GameFailure>(
  error: unknown,
): error is T {
  return (
    typeof error === "object" &&
    error !== null &&
    "kind" in error &&
    "message" in error
  );
}

function megabytes(bytes: number): number {
  return Math.round(bytes / BYTES_PER_MB);
}

function describeInstall(current: InstallStatus | null): string {
  if (current?.waiting) return "Waiting for another launcher to finish";
  if (!current?.step) return "Preparing";
  const { done, total } = current.progress;
  const label = STEP_LABELS[current.step];
  return total > 0
    ? `${label} · ${megabytes(done)} of ${megabytes(total)} MB`
    : label;
}

function playFailed(error: unknown, action: Action): Play {
  if (!isFailure<GameFailure>(error)) {
    return { status: "failed", message: UNKNOWN_FAILURES[action], action };
  }
  if (error.kind === "in-progress") {
    return { status: "installing", current: null, joined: true };
  }
  if (error.kind === "already-running") {
    return { status: "playing", joined: true };
  }
  return { status: "failed", message: error.message, action };
}

function installPolled(now: Play, current: InstallStatus): Play {
  if (now.status !== "installing") return now;
  if (now.joined && !current.running) return { status: "idle" };
  return { ...now, current };
}

function gamePolled(now: Play, running: boolean): Play {
  return now.status === "playing" && now.joined && !running
    ? { status: "idle" }
    : now;
}

function signedOut(error: unknown): View {
  const visible =
    isFailure<AuthFailure>(error) && !QUIET_FAILURES.includes(error.kind);
  return { status: "signed-out", error: visible ? error : null };
}

function App() {
  const [info, setInfo] = useState<LauncherInfo | null>(null);
  const [view, setView] = useState<View>({ status: "loading" });
  const [update, setUpdate] = useState<AvailableUpdate | null>(null);
  const [retrying, setRetrying] = useState(false);
  const [play, setPlay] = useState<Play>({ status: "idle" });
  const [memory, setMemoryState] = useState<MemorySetting | null>(null);
  const memoryRequest = useRef(0);

  useEffect(() => {
    getLauncherInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
    checkForUpdate()
      .then((version) =>
        setUpdate(version ? { version, installing: false, error: null } : null),
      )
      .catch(() => setUpdate(null));
    getInstallStatus()
      .then((current) => {
        if (current.running) {
          setPlay({ status: "installing", current, joined: true });
        }
      })
      .catch(() => undefined);
    isGameRunning()
      .then((running) => {
        if (running) setPlay({ status: "playing", joined: true });
      })
      .catch(() => undefined);
    getMemory()
      .then(setMemoryState)
      .catch(() => setMemoryState(null));
    handleRestore();
  }, []);

  useEffect(() => {
    if (play.status !== "installing") return;
    const timer = setInterval(() => {
      getInstallStatus()
        .then((current) => setPlay((now) => installPolled(now, current)))
        .catch(() => undefined);
    }, INSTALL_STATUS_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [play.status]);

  const joinedGame = play.status === "playing" && play.joined;
  useEffect(() => {
    if (!joinedGame) return;
    const timer = setInterval(() => {
      isGameRunning()
        .then((running) => setPlay((now) => gamePolled(now, running)))
        .catch(() => undefined);
    }, GAME_STATUS_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [joinedGame]);

  function handleRestore() {
    setView({ status: "loading" });
    restoreSession()
      .then((profile) =>
        setView(profile ? { status: "signed-in", profile } : signedOut(null)),
      )
      .catch((error: unknown) => setView(signedOut(error)));
  }

  function handleRetryApp() {
    setRetrying(true);
    restoreSession()
      .then((profile) =>
        setView(profile ? { status: "signed-in", profile } : signedOut(null)),
      )
      .catch((error: unknown) => setView(signedOut(error)))
      .finally(() => setRetrying(false));
  }

  function handleSignIn() {
    setView({ status: "waiting" });
    signIn()
      .then((profile) => setView({ status: "signed-in", profile }))
      .catch((error: unknown) => setView(signedOut(error)));
  }

  function handleCancel() {
    cancelSignIn().catch(() => setView(signedOut(null)));
  }

  function handleSignOut() {
    signOut()
      .then(() => setView(signedOut(null)))
      .catch((error: unknown) => setView(signedOut(error)));
  }

  function handleUpdate() {
    setUpdate(
      (current) => current && { ...current, installing: true, error: null },
    );
    installUpdate().catch((error: unknown) =>
      setUpdate(
        (current) =>
          current && {
            ...current,
            installing: false,
            error:
              typeof error === "string"
                ? error
                : "The update could not be installed",
          },
      ),
    );
  }

  function handleFailed(error: unknown, action: Action) {
    if (
      isFailure<GameFailure>(error) &&
      (error.kind === "not-a-member" || error.kind === "banned")
    ) {
      setPlay({ status: "idle" });
      setView({
        status: "signed-out",
        error: { kind: error.kind, message: error.message },
      });
      return;
    }
    if (isFailure<GameFailure>(error) && error.kind === "signed-out") {
      setPlay({ status: "idle" });
      setView({
        status: "signed-out",
        error: { kind: "session-expired", message: error.message },
      });
      return;
    }
    setPlay(playFailed(error, action));
  }

  function handlePlay() {
    setPlay({ status: "installing", current: null, joined: false });
    startInstall()
      .then(() => {
        setPlay({ status: "playing", joined: false });
        return startGame();
      })
      .then((exit) => setPlay({ status: exit.crashed ? "crashed" : "idle" }))
      .catch((error: unknown) => handleFailed(error, "play"));
  }

  function handleRepair() {
    setPlay({ status: "installing", current: null, joined: false });
    repairInstall()
      .then(() => setPlay({ status: "idle" }))
      .catch((error: unknown) => handleFailed(error, "repair"));
  }

  function handleMemoryMove(memoryMb: number) {
    setMemoryState((now) => now && { ...now, memoryMb });
  }

  function handleMemoryChosen(memoryMb: number) {
    const request = ++memoryRequest.current;
    const show = (stored: MemorySetting) => {
      if (request === memoryRequest.current) setMemoryState(stored);
    };
    setMemory(memoryMb)
      .then(show)
      .catch(() =>
        getMemory()
          .then(show)
          .catch(() => undefined),
      );
  }

  function handleOpenApplyPage() {
    openApplyPage().catch(() => undefined);
  }

  function handleOpenLogFolder() {
    openLogFolder().catch(() => undefined);
  }

  return (
    <main className="bg-background text-foreground flex h-full flex-col items-center justify-center gap-6">
      <h1 className="text-3xl font-semibold tracking-tight">Createrington</h1>

      {view.status === "signed-out" && (
        <>
          {view.error && (
            <p className="text-destructive max-w-md text-center text-sm">
              {view.error.message}
            </p>
          )}
          {view.error?.kind === "not-a-member" && (
            <Button variant="outline" onClick={handleOpenApplyPage}>
              Apply to join
            </Button>
          )}
          {view.error?.kind === "app-unavailable" && (
            <Button variant="outline" onClick={handleRestore}>
              Try again
            </Button>
          )}
          <Button size="lg" onClick={handleSignIn}>
            <span className="grid grid-cols-2 gap-px">
              <span className="bg-primary-foreground size-1.5" />
              <span className="bg-primary-foreground size-1.5" />
              <span className="bg-primary-foreground size-1.5" />
              <span className="bg-primary-foreground size-1.5" />
            </span>
            Sign in with Microsoft
          </Button>
        </>
      )}

      {view.status === "waiting" && (
        <>
          <p className="flex items-center gap-3 text-sm">
            <span className="border-muted border-t-primary size-4 animate-spin rounded-full border-2" />
            Finish signing in in your browser
          </p>
          <Button variant="outline" onClick={handleCancel}>
            Cancel
          </Button>
        </>
      )}

      {view.status === "signed-in" && (
        <>
          <div className="flex items-center gap-3">
            <PlayerHead skinUrl={view.profile.skinUrl} />
            <div className="flex flex-col items-start">
              <span className="font-semibold">{view.profile.name}</span>
              <button
                type="button"
                className="text-muted-foreground hover:text-foreground text-xs underline underline-offset-2"
                onClick={handleSignOut}
              >
                Sign out
              </button>
            </div>
          </div>
          {!view.profile.appReachable && (
            <p className="text-muted-foreground flex items-center gap-2 text-sm">
              Could not reach Createrington
              <button
                type="button"
                className="hover:text-foreground underline underline-offset-2 disabled:no-underline"
                disabled={retrying}
                onClick={handleRetryApp}
              >
                {retrying ? "Trying again" : "Try again"}
              </button>
            </p>
          )}
          {play.status === "installing" && (
            <p className="text-muted-foreground text-sm">
              {describeInstall(play.current)}
            </p>
          )}
          {play.status === "playing" && (
            <p className="text-muted-foreground text-sm">
              Minecraft is running
            </p>
          )}
          {play.status === "failed" && (
            <p className="text-destructive max-w-md text-center text-sm">
              {play.message}
            </p>
          )}
          {play.status === "crashed" && (
            <>
              <p className="text-destructive text-sm">The game crashed</p>
              <Button variant="outline" onClick={handleOpenLogFolder}>
                Open log folder
              </Button>
            </>
          )}
          <Button
            size="lg"
            disabled={play.status === "installing" || play.status === "playing"}
            onClick={handlePlay}
          >
            {play.status === "failed" && play.action === "play"
              ? "Try again"
              : "Play"}
          </Button>
          {memory && (
            <label className="text-muted-foreground flex items-center gap-3 text-sm">
              Memory
              <input
                type="range"
                className="accent-primary w-40"
                min={memory.minMb}
                max={memory.maxMb}
                step={memory.stepMb}
                value={memory.memoryMb}
                disabled={play.status === "playing"}
                onChange={(event) =>
                  handleMemoryMove(Number(event.target.value))
                }
                onPointerUp={(event) =>
                  handleMemoryChosen(Number(event.currentTarget.value))
                }
                onKeyUp={(event) =>
                  handleMemoryChosen(Number(event.currentTarget.value))
                }
              />
              <span className="text-foreground w-12 tabular-nums">
                {memory.memoryMb / MB_PER_GB} GB
              </span>
            </label>
          )}
        </>
      )}

      {update && (
        <div className="flex flex-col items-center gap-2">
          <div className="flex items-center gap-3 text-sm">
            <span>Version {update.version} is available</span>
            <Button
              size="sm"
              variant="outline"
              disabled={update.installing}
              onClick={handleUpdate}
            >
              {update.installing ? "Updating" : "Update"}
            </Button>
          </div>
          {update.error && (
            <p className="text-destructive max-w-md text-center text-xs">
              {update.error}
            </p>
          )}
        </div>
      )}

      <p className="text-muted-foreground text-xs">
        {info
          ? `v${info.version} · ${info.channel} · ${info.apiBaseUrl}`
          : "Not running inside the launcher shell"}
      </p>
      <div className="flex items-center gap-4">
        {view.status === "signed-in" && (
          <button
            type="button"
            className="text-muted-foreground hover:text-foreground text-xs underline underline-offset-2 disabled:no-underline"
            disabled={play.status === "installing" || play.status === "playing"}
            onClick={handleRepair}
          >
            Repair
          </button>
        )}
        <button
          type="button"
          className="text-muted-foreground hover:text-foreground text-xs underline underline-offset-2"
          onClick={handleOpenLogFolder}
        >
          Open log folder
        </button>
      </div>
    </main>
  );
}

export default App;

import { useEffect, useState } from "react";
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
  getInstallStatus,
  startInstall,
  type InstallFailure,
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

type Install =
  | { status: "idle" }
  | { status: "running"; current: InstallStatus | null; joined: boolean }
  | { status: "done" }
  | { status: "failed"; message: string };

interface AvailableUpdate {
  version: string;
  installing: boolean;
  error: string | null;
}

const QUIET_FAILURES: AuthFailure["kind"][] = ["cancelled", "in-progress"];

const STEP_LABELS: Record<InstallStep, string> = {
  java: "Downloading Java",
  minecraft: "Downloading Minecraft",
};

const INSTALL_STATUS_INTERVAL_MS = 250;
const BYTES_PER_MB = 1_000_000;

function isFailure<T extends AuthFailure | InstallFailure>(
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

function installFailed(error: unknown): Install {
  if (!isFailure<InstallFailure>(error)) {
    return { status: "failed", message: "The install failed. Try again." };
  }
  if (error.kind === "in-progress") {
    return { status: "running", current: null, joined: true };
  }
  return { status: "failed", message: error.message };
}

function installPolled(now: Install, current: InstallStatus): Install {
  if (now.status !== "running") return now;
  if (now.joined && !current.running) return { status: "idle" };
  return { ...now, current };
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
  const [install, setInstall] = useState<Install>({ status: "idle" });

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
          setInstall({ status: "running", current, joined: true });
        }
      })
      .catch(() => undefined);
    handleRestore();
  }, []);

  useEffect(() => {
    if (install.status !== "running") return;
    const timer = setInterval(() => {
      getInstallStatus()
        .then((current) => setInstall((now) => installPolled(now, current)))
        .catch(() => undefined);
    }, INSTALL_STATUS_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [install.status]);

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

  function handlePlay() {
    setInstall({ status: "running", current: null, joined: false });
    startInstall()
      .then(() => setInstall({ status: "done" }))
      .catch((error: unknown) => setInstall(installFailed(error)));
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
          {install.status === "running" && (
            <p className="text-muted-foreground text-sm">
              {describeInstall(install.current)}
            </p>
          )}
          {install.status === "failed" && (
            <p className="text-destructive max-w-md text-center text-sm">
              {install.message}
            </p>
          )}
          {install.status === "done" && (
            <p className="text-muted-foreground text-sm">
              Minecraft is installed
            </p>
          )}
          <Button
            size="lg"
            disabled={install.status === "running" || install.status === "done"}
            onClick={handlePlay}
          >
            {install.status === "failed" ? "Try again" : "Play"}
          </Button>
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
      <button
        type="button"
        className="text-muted-foreground hover:text-foreground text-xs underline underline-offset-2"
        onClick={handleOpenLogFolder}
      >
        Open log folder
      </button>
    </main>
  );
}

export default App;

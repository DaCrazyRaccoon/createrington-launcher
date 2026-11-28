import { useCallback, useEffect, useRef, useState } from "react";
import { failureText, hasKind } from "@/lib/failure";
import { onUpdateRequired } from "@/lib/invoke";
import {
  checkForUpdate,
  downloadUpdate,
  installUpdate,
  isBusy,
  onUpdateProgress,
  stopUpdate,
  updatesAtStart,
  type AvailableUpdate,
  type UpdateState,
  type UpdateStanding,
} from "@/lib/update";

export interface LauncherUpdate extends UpdateStanding {
  checking: boolean;
  install: () => void;
  download: () => void;
  stop: () => void;
  recheck: () => void;
}

const UNKNOWN_FAILURE = "The update could not be installed.";

function failed(error: unknown): UpdateState {
  return {
    status: "failed",
    error: failureText(error, UNKNOWN_FAILURE),
    downloadHelps:
      !hasKind(error, "update-signature") &&
      !hasKind(error, "update-game-running"),
  };
}

export function useLauncherUpdate(): LauncherUpdate {
  const [available, setAvailable] = useState<AvailableUpdate | null>(null);
  const [required, setRequired] = useState(false);
  const [checking, setChecking] = useState(true);
  const [atStart, setAtStart] = useState<boolean | null>(null);
  const [startSettled, setStartSettled] = useState(false);
  const refused = useRef(false);
  const inFlight = useRef<Promise<void> | null>(null);
  const starting = useRef(false);
  const firstCheck = useRef(true);

  const begin = useCallback(() => {
    if (starting.current) return;
    starting.current = true;
    setAvailable(
      (now) =>
        now && { ...now, state: { status: "installing", progress: null } },
    );
    installUpdate().catch((error: unknown) => {
      if (hasKind(error, "update-running")) return;
      starting.current = false;
      setStartSettled(true);
      const state: UpdateState = hasKind(error, "update-stopped")
        ? { status: "offered" }
        : failed(error);
      setAvailable((now) => now && { ...now, state });
    });
  }, []);

  const save = useCallback(() => {
    if (starting.current) return;
    starting.current = true;
    setAvailable(
      (now) => now && { ...now, state: { status: "saving", progress: null } },
    );
    downloadUpdate()
      .then((folder) => {
        starting.current = false;
        setAvailable(
          (now) => now && { ...now, state: { status: "saved", folder } },
        );
      })
      .catch((error: unknown) => {
        if (hasKind(error, "update-running")) return;
        starting.current = false;
        setAvailable((now) => now && { ...now, state: failed(error) });
      });
  }, []);

  const check = useCallback(() => {
    if (inFlight.current) return inFlight.current;
    const first = firstCheck.current;
    firstCheck.current = false;
    let automatic = false;
    const run = checkForUpdate()
      .then((offer) => {
        const found: AvailableUpdate | null = offer
          ? {
              version: offer.version,
              manual: offer.manual,
              state: { status: "offered" },
            }
          : null;
        setAvailable((now) => (isBusy(now) ? now : found));
        if (offer?.required) {
          refused.current = true;
          setRequired(true);
        }
        automatic = first && offer?.automatic === true;
        if (automatic) begin();
      })
      .catch(() => setAvailable((now) => (isBusy(now) ? now : null)))
      .finally(() => {
        inFlight.current = null;
        setChecking(false);
        if (!automatic) setStartSettled(true);
      });
    inFlight.current = run;
    return run;
  }, [begin]);

  useEffect(() => {
    let live = true;
    updatesAtStart()
      .catch(() => false)
      .then((waits) => {
        if (live) setAtStart(waits);
      });
    void check();
    return () => {
      live = false;
    };
  }, [check]);

  useEffect(
    () =>
      onUpdateRequired(() => {
        if (refused.current) return;
        refused.current = true;
        setRequired(true);
        setChecking(true);
        void check();
      }),
    [check],
  );

  const busy = isBusy(available);
  useEffect(() => {
    if (!busy) return;
    return onUpdateProgress((progress) =>
      setAvailable((now) =>
        now?.state.status === "installing" || now?.state.status === "saving"
          ? {
              ...now,
              state: {
                ...now.state,
                progress: progress ?? now.state.progress,
              },
            }
          : now,
      ),
    );
  }, [busy]);

  return {
    available,
    required,
    checking,
    holding: atStart !== false && !startSettled,
    install() {
      if (busy) return;
      if (available?.manual) save();
      else begin();
    },
    download() {
      if (!busy) save();
    },
    stop() {
      stopUpdate().catch(() => undefined);
    },
    recheck() {
      setChecking(true);
      void check();
    },
  };
}

import { useCallback, useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import { onUpdateRequired } from "@/lib/invoke";
import { openPage } from "@/lib/links";
import {
  checkForUpdate,
  getUpdateProgress,
  installUpdate,
  type UpdateDownload,
} from "@/lib/update";

export interface AvailableUpdate {
  version: string;
  downloadUrl: string | null;
  installing: boolean;
  progress: UpdateDownload | null;
  error: string | null;
}

export interface LauncherUpdate {
  available: AvailableUpdate | null;
  required: boolean;
  checking: boolean;
  install: () => void;
  recheck: () => void;
}

const UNKNOWN_FAILURE = "The update could not be installed";
const PROGRESS_INTERVAL_MS = 250;

export function useLauncherUpdate(): LauncherUpdate {
  const [available, setAvailable] = useState<AvailableUpdate | null>(null);
  const [required, setRequired] = useState(false);
  const [checking, setChecking] = useState(true);
  const refused = useRef(false);
  const inFlight = useRef<Promise<void> | null>(null);
  const starting = useRef(false);

  const check = useCallback(() => {
    if (inFlight.current) return inFlight.current;
    const run = checkForUpdate()
      .then((offer) => {
        const found: AvailableUpdate | null = offer
          ? {
              version: offer.version,
              downloadUrl: offer.downloadUrl,
              installing: false,
              progress: null,
              error: null,
            }
          : null;
        setAvailable((now) => (now?.installing ? now : found));
        if (offer?.required) {
          refused.current = true;
          setRequired(true);
        }
      })
      .catch(() => setAvailable((now) => (now?.installing ? now : null)))
      .finally(() => {
        inFlight.current = null;
        setChecking(false);
      });
    inFlight.current = run;
    return run;
  }, []);

  useEffect(() => {
    void check();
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

  const installing = available?.installing ?? false;
  useEffect(() => {
    if (!installing) return;
    const timer = setInterval(() => {
      getUpdateProgress()
        .then((progress) =>
          setAvailable((now) =>
            now?.installing
              ? { ...now, progress: progress ?? now.progress }
              : now,
          ),
        )
        .catch(() => undefined);
    }, PROGRESS_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [installing]);

  return {
    available,
    required,
    checking,
    install() {
      if (available?.downloadUrl) {
        openPage(available.downloadUrl);
        return;
      }
      if (starting.current || available?.installing) return;
      starting.current = true;
      setAvailable(
        (now) =>
          now && { ...now, installing: true, progress: null, error: null },
      );
      installUpdate().catch((error: unknown) => {
        if (isFailure(error) && error.kind === "update-running") return;
        starting.current = false;
        setAvailable(
          (now) =>
            now && {
              ...now,
              installing: false,
              progress: null,
              error: isFailure(error) ? error.message : UNKNOWN_FAILURE,
            },
        );
      });
    },
    recheck() {
      setChecking(true);
      void check();
    },
  };
}

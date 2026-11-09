import { useCallback, useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import { onUpdateRequired } from "@/lib/invoke";
import { openPage } from "@/lib/links";
import {
  checkForUpdate,
  getUpdateProgress,
  installUpdate,
  updatesAtStart,
  type UpdateDownload,
} from "@/lib/update";

export interface AvailableUpdate {
  version: string;
  downloadUrl: string;
  manual: boolean;
  installing: boolean;
  progress: UpdateDownload | null;
  error: string | null;
}

export interface LauncherUpdate {
  available: AvailableUpdate | null;
  required: boolean;
  checking: boolean;
  holding: boolean;
  install: () => void;
  download: () => void;
  recheck: () => void;
}

const UNKNOWN_FAILURE = "The update could not be installed";
const PROGRESS_INTERVAL_MS = 250;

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
      (now) => now && { ...now, installing: true, progress: null, error: null },
    );
    installUpdate().catch((error: unknown) => {
      if (isFailure(error) && error.kind === "update-running") return;
      starting.current = false;
      setStartSettled(true);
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
              downloadUrl: offer.downloadUrl,
              manual: offer.manual,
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
        automatic = first && offer?.automatic === true;
        if (automatic) begin();
      })
      .catch(() => setAvailable((now) => (now?.installing ? now : null)))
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
    holding: atStart !== false && !startSettled,
    install() {
      if (available?.manual) {
        openPage(available.downloadUrl);
        return;
      }
      if (available?.installing) return;
      begin();
    },
    download() {
      if (available) openPage(available.downloadUrl);
    },
    recheck() {
      setChecking(true);
      void check();
    },
  };
}

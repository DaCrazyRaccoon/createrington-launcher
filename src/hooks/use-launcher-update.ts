import { useCallback, useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import { onUpdateRequired } from "@/lib/invoke";
import { openPage } from "@/lib/links";
import {
  checkForUpdate,
  installUpdate,
  isInstalling,
  onUpdateProgress,
  progressOf,
  updatesAtStart,
  type AvailableUpdate,
  type ShellFailure,
  type UpdateStanding,
} from "@/lib/update";

export interface LauncherUpdate extends UpdateStanding {
  checking: boolean;
  install: () => void;
  download: () => void;
  recheck: () => void;
}

const UNKNOWN_FAILURE = "The update could not be installed";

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
      if (isFailure<ShellFailure>(error) && error.kind === "update-running")
        return;
      starting.current = false;
      setStartSettled(true);
      setAvailable(
        (now) =>
          now && {
            ...now,
            state: {
              status: "failed",
              error: isFailure(error) ? error.message : UNKNOWN_FAILURE,
            },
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
              state: { status: "offered" },
            }
          : null;
        setAvailable((now) => (isInstalling(now) ? now : found));
        if (offer?.required) {
          refused.current = true;
          setRequired(true);
        }
        automatic = first && offer?.automatic === true;
        if (automatic) begin();
      })
      .catch(() => setAvailable((now) => (isInstalling(now) ? now : null)))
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

  const installing = isInstalling(available);
  useEffect(() => {
    if (!installing) return;
    return onUpdateProgress((progress) =>
      setAvailable((now) =>
        now && isInstalling(now)
          ? {
              ...now,
              state: {
                status: "installing",
                progress: progress ?? progressOf(now),
              },
            }
          : now,
      ),
    );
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
      if (installing) return;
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

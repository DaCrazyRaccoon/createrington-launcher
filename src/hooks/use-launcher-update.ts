import { useEffect, useState } from "react";
import { checkForUpdate, installUpdate } from "../lib/update";

export interface AvailableUpdate {
  version: string;
  installing: boolean;
  error: string | null;
}

export interface LauncherUpdate {
  available: AvailableUpdate | null;
  install: () => void;
}

const UNKNOWN_FAILURE = "The update could not be installed";

export function useLauncherUpdate(): LauncherUpdate {
  const [available, setAvailable] = useState<AvailableUpdate | null>(null);

  useEffect(() => {
    checkForUpdate()
      .then((version) =>
        setAvailable(
          version ? { version, installing: false, error: null } : null,
        ),
      )
      .catch(() => setAvailable(null));
  }, []);

  return {
    available,
    install() {
      setAvailable((now) => now && { ...now, installing: true, error: null });
      installUpdate().catch((error: unknown) =>
        setAvailable(
          (now) =>
            now && {
              ...now,
              installing: false,
              error: typeof error === "string" ? error : UNKNOWN_FAILURE,
            },
        ),
      );
    },
  };
}

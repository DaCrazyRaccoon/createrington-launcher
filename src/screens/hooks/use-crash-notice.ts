import { t } from "@lingui/core/macro";
import { useEffect, useRef } from "react";
import { launcherCrashText, takeLastCrash } from "@/lib/launcher";
import { showFailure } from "@/components/toasts/show";

export function useCrashNotice(onDiagnostics: () => void): void {
  const latest = useRef(onDiagnostics);

  useEffect(() => {
    latest.current = onDiagnostics;
  });

  useEffect(() => {
    takeLastCrash()
      .then((crash) => {
        if (!crash) return;
        showFailure(launcherCrashText(crash.count), {
          label: t`Diagnostics`,
          onClick: () => latest.current(),
        });
      })
      .catch(() => undefined);
  }, []);
}

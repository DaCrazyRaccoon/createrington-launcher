import { useEffect, useRef } from "react";
import { crashText, takeLastCrash } from "@/lib/launcher";
import { showFailure } from "@/lib/toasts";

export function useCrashNotice(onDiagnostics: () => void): void {
  const latest = useRef(onDiagnostics);

  useEffect(() => {
    latest.current = onDiagnostics;
  });

  useEffect(() => {
    takeLastCrash()
      .then((crash) => {
        if (!crash) return;
        showFailure(crashText(crash.count), {
          label: "Diagnostics",
          onClick: () => latest.current(),
        });
      })
      .catch(() => undefined);
  }, []);
}

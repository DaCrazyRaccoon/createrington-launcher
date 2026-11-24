import { useEffect } from "react";
import { setAsideText, takeSetAsideSettings } from "@/lib/settings";
import { showFailure } from "@/components/toasts/show";

export function useSetAsideNotice(): void {
  useEffect(() => {
    takeSetAsideSettings()
      .then((kept) => {
        if (kept !== null) showFailure(setAsideText(kept));
      })
      .catch(() => undefined);
  }, []);
}

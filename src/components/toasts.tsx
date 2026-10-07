import { useEffect } from "react";
import { Toaster } from "@createrington/ui";
import { releaseHeldToasts } from "../lib/toasts";

const TITLE_BAR_PX = 36;

export function Toasts() {
  useEffect(() => {
    window.addEventListener("focus", releaseHeldToasts);
    return () => window.removeEventListener("focus", releaseHeldToasts);
  }, []);

  return (
    <Toaster
      position="top-right"
      offset={{ top: TITLE_BAR_PX + 8, right: 12 }}
      visibleToasts={3}
      closeButton
      style={{ zIndex: 40, fontFamily: "inherit" }}
    />
  );
}

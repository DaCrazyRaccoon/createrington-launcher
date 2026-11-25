import { useEffect } from "react";
import { Toaster } from "@createrington/ui";
import { holdToasts, releaseToasts } from "@/components/toasts/show";

const TITLE_BAR_PX = 36;
const ABOVE_VIEWERS = 55;

export function Toasts() {
  useEffect(() => {
    window.addEventListener("blur", holdToasts);
    window.addEventListener("focus", releaseToasts);
    return () => {
      window.removeEventListener("blur", holdToasts);
      window.removeEventListener("focus", releaseToasts);
    };
  }, []);

  return (
    <Toaster
      position="top-right"
      offset={{ top: TITLE_BAR_PX + 8, right: 12 }}
      visibleToasts={3}
      style={{ zIndex: ABOVE_VIEWERS, fontFamily: "inherit" }}
    />
  );
}

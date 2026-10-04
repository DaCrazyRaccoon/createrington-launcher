import { useEffect, useState } from "react";
import { isWindowMaximized } from "../lib/window";

export function useWindowMaximized(): boolean {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const read = () => {
      isWindowMaximized()
        .then(setMaximized)
        .catch(() => setMaximized(false));
    };
    read();
    window.addEventListener("resize", read);
    return () => window.removeEventListener("resize", read);
  }, []);

  return maximized;
}

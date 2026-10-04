import { useEffect, useState } from "react";
import { isWindowMaximized } from "../lib/window";

let lastKnown = false;

export function useWindowMaximized(): boolean {
  const [maximized, setMaximized] = useState(lastKnown);

  useEffect(() => {
    let unmounted = false;
    const read = () => {
      isWindowMaximized()
        .then((value) => {
          lastKnown = value;
          if (!unmounted) setMaximized(value);
        })
        .catch(() => undefined);
    };
    read();
    window.addEventListener("resize", read);
    return () => {
      unmounted = true;
      window.removeEventListener("resize", read);
    };
  }, []);

  return maximized;
}

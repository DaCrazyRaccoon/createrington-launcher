import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export function useFileDrop(
  active: boolean,
  onDrop: (paths: string[]) => void,
): boolean {
  const [dragging, setDragging] = useState(false);
  const dropped = useRef(onDrop);

  useEffect(() => {
    dropped.current = onDrop;
  });

  useEffect(() => {
    if (!active) return;
    let unlisten: (() => void) | null = null;
    let gone = false;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter") setDragging(true);
        else if (event.payload.type === "leave") setDragging(false);
        else if (event.payload.type === "drop") {
          setDragging(false);
          if (event.payload.paths.length > 0) {
            dropped.current(event.payload.paths);
          }
        }
      })
      .then((stop) => {
        if (gone) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      gone = true;
      unlisten?.();
      setDragging(false);
    };
  }, [active]);

  return dragging;
}

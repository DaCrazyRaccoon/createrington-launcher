import { useEffect, useState } from "react";
import { useLatest } from "@/hooks/use-latest";
import { onFileDrop } from "@/lib/window";

export function useFileDrop(
  active: boolean,
  onDrop: (paths: string[]) => void,
): boolean {
  const [dragging, setDragging] = useState(false);
  const dropped = useLatest(onDrop);

  useEffect(() => {
    if (!active) return;
    const stop = onFileDrop((drop) => {
      setDragging(drop.type === "enter");
      if (drop.type === "drop" && drop.paths.length > 0) {
        dropped.current(drop.paths);
      }
    });
    return () => {
      stop();
      setDragging(false);
    };
  }, [active, dropped]);

  return dragging;
}

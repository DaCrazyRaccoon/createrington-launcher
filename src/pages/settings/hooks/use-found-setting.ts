import { useCallback, useEffect, useState, type RefObject } from "react";
import { isMotionReduced } from "@/lib/motion";

const LIT = {
  backgroundColor: "var(--selected)",
  boxShadow: "0 0 0 8px var(--selected)",
};
const FOUND: Keyframe[] = [
  LIT,
  { ...LIT, offset: 0.55 },
  { backgroundColor: "transparent", boxShadow: "0 0 0 8px transparent" },
];
const FOUND_MS = 1800;

export function useFoundSetting(
  area: RefObject<HTMLElement | null>,
): (id: string) => void {
  const [found, setFound] = useState<{ id: string } | null>(null);

  useEffect(() => {
    if (!found) return;
    let flash: Animation | undefined;
    const frame = requestAnimationFrame(() => {
      const row = area.current?.querySelector<HTMLElement>(
        `[data-setting="${found.id}"]`,
      );
      if (!row) return;
      row.scrollIntoView({
        block: "center",
        behavior: isMotionReduced() ? "instant" : "smooth",
      });
      flash = row.animate(FOUND, { duration: FOUND_MS, easing: "ease-in" });
    });
    return () => {
      cancelAnimationFrame(frame);
      flash?.cancel();
    };
  }, [area, found]);

  return useCallback((id: string) => setFound({ id }), []);
}

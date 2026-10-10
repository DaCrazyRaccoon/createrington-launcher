import { useEffect, useState, type RefObject } from "react";

export interface RowWindow {
  start: number;
  end: number;
}

interface RowSizes {
  rowHeight: number;
  headerHeight: number;
  overscan: number;
}

export function useRowWindow(
  scroller: RefObject<HTMLDivElement | null>,
  count: number,
  { rowHeight, headerHeight, overscan }: RowSizes,
): RowWindow {
  const [range, setRange] = useState<RowWindow>({ start: 0, end: 0 });

  useEffect(() => {
    const element = scroller.current;
    if (!element) return;
    let frame = 0;
    const update = () => {
      frame = 0;
      const top = Math.max(0, element.scrollTop - headerHeight);
      const first = Math.floor(top / rowHeight);
      const last = Math.ceil((top + element.clientHeight) / rowHeight);
      const start = Math.max(0, first - overscan);
      const end = Math.min(count, last + overscan);
      setRange((previous) =>
        previous.start === start && previous.end === end
          ? previous
          : { start, end },
      );
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    update();
    element.addEventListener("scroll", schedule, { passive: true });
    const resize = new ResizeObserver(schedule);
    resize.observe(element);
    return () => {
      element.removeEventListener("scroll", schedule);
      resize.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  }, [scroller, count, rowHeight, headerHeight, overscan]);

  return range;
}

import type { RefObject } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";

interface RowSizes {
  rowHeight: number;
  headerHeight: number;
  overscan: number;
}

export interface VirtualRows {
  start: number;
  end: number;
  spacers: { before: number; after: number };
  moving: boolean;
}

export function useVirtualRows(
  scroller: RefObject<HTMLDivElement | null>,
  count: number,
  { rowHeight, headerHeight, overscan }: RowSizes,
): VirtualRows {
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: () => rowHeight,
    scrollMargin: headerHeight,
    overscan,
  });
  const items = virtualizer.getVirtualItems();
  const start = items.length > 0 ? items[0].index : 0;
  const end = items.length > 0 ? items[items.length - 1].index + 1 : 0;

  return {
    start,
    end,
    spacers: {
      before: start * rowHeight,
      after: (count - end) * rowHeight,
    },
    moving: virtualizer.isScrolling,
  };
}

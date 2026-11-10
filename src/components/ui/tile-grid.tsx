import {
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { tileGridShape } from "@/lib/tileGrid";

const MIN_TILE_WIDTH = 240;
const GAP_X = 12;
const GAP_Y = 16;
const PADDING_X = 24;
const PADDING_TOP = 16;
const PADDING_BOTTOM = 20;
const OVERSCAN_ROWS = 2;

const SPACING: CSSProperties = {
  columnGap: GAP_X,
  rowGap: GAP_Y,
  paddingInline: PADDING_X,
};

const LOADING: CSSProperties = {
  ...SPACING,
  paddingTop: PADDING_TOP,
  paddingBottom: PADDING_BOTTOM,
  gridTemplateColumns: `repeat(auto-fill, minmax(min(${MIN_TILE_WIDTH}px, 100%), 1fr))`,
};

export function TileGridSkeleton({ children }: { children: ReactNode }) {
  return (
    <div className="grid" style={LOADING}>
      {children}
    </div>
  );
}

interface TileGridProps<T> {
  scroller: RefObject<HTMLDivElement | null>;
  items: T[];
  itemKey: (item: T) => string;
  captionHeight: number;
  children: (item: T, index: number) => ReactNode;
}

export function TileGrid<T>({
  scroller,
  items,
  itemKey,
  captionHeight,
  children,
}: TileGridProps<T>) {
  const grid = useRef<HTMLUListElement>(null);
  const [width, setWidth] = useState(0);

  useLayoutEffect(() => {
    const element = grid.current;
    if (!element) return;
    const measure = () => setWidth(element.clientWidth - 2 * PADDING_X);
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(element);
    return () => resize.disconnect();
  }, []);

  const { columns, rows, rowHeight } = tileGridShape(width, items.length, {
    minTileWidth: MIN_TILE_WIDTH,
    gap: GAP_X,
    captionHeight,
  });
  const virtualizer = useVirtualizer({
    count: width > 0 ? rows : 0,
    getScrollElement: () => scroller.current,
    estimateSize: () => rowHeight,
    gap: GAP_Y,
    paddingStart: PADDING_TOP,
    paddingEnd: PADDING_BOTTOM,
    overscan: OVERSCAN_ROWS,
  });

  useLayoutEffect(() => {
    virtualizer.measure();
  }, [virtualizer, rowHeight]);

  const shown = virtualizer.getVirtualItems();
  const first = shown.length > 0 ? shown[0] : undefined;
  const last = shown.length > 0 ? shown[shown.length - 1] : undefined;
  const start = first ? first.index * columns : 0;
  const end = last ? Math.min(items.length, (last.index + 1) * columns) : 0;

  return (
    <ul
      ref={grid}
      className="grid"
      style={{
        ...SPACING,
        paddingTop: first ? first.start : PADDING_TOP,
        paddingBottom: last
          ? virtualizer.getTotalSize() - last.end
          : PADDING_BOTTOM,
        gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
        gridAutoRows: rowHeight,
      }}
    >
      {items.slice(start, end).map((item, offset) => (
        <li key={itemKey(item)} className="min-w-0">
          {children(item, start + offset)}
        </li>
      ))}
    </ul>
  );
}

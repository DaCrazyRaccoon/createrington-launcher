import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { cn } from "@createrington/ui";
import { useVirtualizer } from "@tanstack/react-virtual";
import { pictureKeeper } from "@/lib/kept-pictures";
import { tileGridShape } from "@/lib/tile-grid";
import { tileColumns } from "@/lib/track-widths";
import { PICTURE_TILE_TEXT_HEIGHT } from "@/components/ui/picture-tile";

const MIN_TILE_WIDTH = 240;
const GAP_X = 12;
const GAP_Y = 16;
const PADDING_X = 24;
const PADDING_TOP = 16;
const PADDING_BOTTOM = 20;
const OVERSCAN_ROWS = 2;
// The WebView never tells Rust that a request was cancelled, so every picture a drag of the
// scrollbar passes is decoded unless its tile waits with asking.
const STAY_MS = 100;
// 600 kept pictures held about 1 GB in the GPU process.
const KEPT_WINDOWS = 3;

const SPACING: CSSProperties = {
  columnGap: GAP_X,
  rowGap: GAP_Y,
  paddingInline: PADDING_X,
};

const LOADING: CSSProperties = {
  ...SPACING,
  ...tileColumns(MIN_TILE_WIDTH),
  paddingTop: PADDING_TOP,
  paddingBottom: PADDING_BOTTOM,
};

const PICTURE = "absolute inset-0 size-full object-cover";
const APPEARING =
  "transition-opacity duration-150 motion-reduce:transition-none";

interface GridPictures {
  moving: boolean;
  holds: (src: string) => boolean;
  knows: (src: string) => boolean;
  keep: (src: string) => void;
}

const Pictures = createContext<GridPictures>({
  moving: false,
  holds: () => false,
  knows: () => false,
  keep: () => {},
});

export function TileGridSkeleton({ children }: { children: ReactNode }) {
  return (
    <div className="grid" style={LOADING}>
      {children}
    </div>
  );
}

interface TileGridProps<T> {
  scroller: HTMLDivElement | null;
  items: T[];
  itemKey: (item: T) => string;
  named?: boolean;
  children: (item: T, index: number) => ReactNode;
}

export function TileGrid<T>({
  scroller,
  items,
  itemKey,
  named = false,
  children,
}: TileGridProps<T>) {
  const grid = useRef<HTMLUListElement>(null);
  const [width, setWidth] = useState(0);
  const [kept] = useState(pictureKeeper);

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
    captionHeight: named
      ? PICTURE_TILE_TEXT_HEIGHT.nameAndCaption
      : PICTURE_TILE_TEXT_HEIGHT.caption,
  });
  const virtualizer = useVirtualizer({
    count: width > 0 ? rows : 0,
    getScrollElement: () => scroller,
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
  const mostKept = KEPT_WINDOWS * (end - start);
  const pictures: GridPictures = {
    moving: virtualizer.isScrolling,
    holds: kept.holds,
    knows: kept.knows,
    keep: (src) => kept.keep(src, mostKept),
  };

  return (
    <Pictures value={pictures}>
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
    </Pictures>
  );
}

interface TilePictureProps {
  src: string;
  costly?: boolean;
  onError?: () => void;
}

export function TilePicture({
  src,
  costly = false,
  onError,
}: TilePictureProps) {
  const pictures = useContext(Pictures);
  const [start] = useState(() => ({
    held: pictures.holds(src),
    moving: pictures.moving,
    waits: costly && pictures.moving && !pictures.knows(src),
  }));
  const [asked, setAsked] = useState(!start.waits);
  const [loaded, setLoaded] = useState(start.held);

  useEffect(() => {
    if (asked) return;
    const stayed = setTimeout(() => setAsked(true), STAY_MS);
    return () => clearTimeout(stayed);
  }, [asked]);

  const askWhileShown = useCallback(
    (picture: HTMLImageElement | null) => {
      if (!picture) return;
      if (!picture.hasAttribute("src")) picture.src = src;
      return () => {
        // An empty src would fire an error, and the page would mark the picture as broken.
        if (!picture.complete) picture.removeAttribute("src");
      };
    },
    [src],
  );

  if (!asked) return null;

  return (
    <img
      ref={askWhileShown}
      src={src}
      alt=""
      draggable={false}
      decoding={start.moving || start.held ? "sync" : undefined}
      className={cn(
        PICTURE,
        !start.moving && !start.held && APPEARING,
        !loaded && "opacity-0",
      )}
      onLoad={() => {
        pictures.keep(src);
        setLoaded(true);
      }}
      onError={onError}
    />
  );
}

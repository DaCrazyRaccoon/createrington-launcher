import {
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type PointerEvent,
  type Ref,
  type WheelEvent,
} from "react";
import { cn } from "@createrington/ui";
import { Maximize, ZoomIn, ZoomOut } from "lucide-react";
import { EDITOR_KEYS, PAN_HINT } from "@/lib/skin-model/editorKeys";
import {
  mirroredAt,
  regionAt,
  regionLabel,
  type Point,
} from "@/lib/skin-model/paint";
import { SHEET_SIDE } from "@/lib/skin-model/parts";
import {
  fittedTo,
  GRID_FROM_SCALE,
  isFitted,
  pannedBy,
  pixelAt,
  zoomedAt,
  zoomLabel,
  type Size,
  type View,
} from "@/lib/skin-model/viewport";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const ZOOM_STEP = 1.5;
const ZOOM_PER_NOTCH = 0.0018;
const NO_ROOM: Size = { width: 0, height: 0 };
const PAN_BUTTONS = [1, 2];

export interface TextureView {
  zoomIn: () => void;
  zoomOut: () => void;
  fit: () => void;
}

interface TextureCanvasProps {
  editor: SkinEditorState;
  moving: boolean;
  ref: Ref<TextureView>;
}

interface Pan {
  x: number;
  y: number;
}

export function TextureCanvas({ editor, moving, ref }: TextureCanvasProps) {
  const holder = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [room, setRoom] = useState<Size>(NO_ROOM);
  const [zoomed, setZoomed] = useState<View | null>(null);
  const [hover, setHover] = useState<Point | null>(null);
  const last = useRef<Point | null>(null);
  const pan = useRef<Pan | null>(null);
  const view = zoomed ?? fittedTo(room);
  const { sheet, revision, regions, grid, mirror } = editor;

  useEffect(() => {
    const box = holder.current;
    if (!box) return;
    const measure = () =>
      setRoom({ width: box.clientWidth, height: box.clientHeight });
    measure();
    const resized = new ResizeObserver(measure);
    resized.observe(box);
    return () => resized.disconnect();
  }, []);

  const zoomBy = useCallback(
    (factor: number, at?: Point) => {
      const centre: Point = at ?? [room.width / 2, room.height / 2];
      const next = zoomedAt(view, room, factor, centre);
      setZoomed(isFitted(next, room) ? null : next);
    },
    [room, view],
  );

  useImperativeHandle(
    ref,
    () => ({
      zoomIn: () => zoomBy(ZOOM_STEP),
      zoomOut: () => zoomBy(1 / ZOOM_STEP),
      fit: () => setZoomed(null),
    }),
    [zoomBy],
  );

  useEffect(() => {
    const target = canvas.current;
    const context = target?.getContext("2d");
    if (!target || !context || room.width === 0 || room.height === 0) return;
    const ratio = window.devicePixelRatio || 1;
    const width = Math.round(room.width * ratio);
    const height = Math.round(room.height * ratio);
    if (target.width !== width || target.height !== height) {
      target.width = width;
      target.height = height;
    }
    const ink = getComputedStyle(target).color;
    const { scale, x, y } = view;
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, room.width, room.height);
    context.fillStyle = ink;
    for (const { area } of regions) {
      const [left, top, columns, rows] = area;
      context.globalAlpha = 0.06;
      context.fillRect(
        x + left * scale,
        y + top * scale,
        columns * scale,
        rows * scale,
      );
      context.globalAlpha = 0.05;
      for (let row = 0; row < rows; row++) {
        for (
          let column = (left + top + row) % 2;
          column < columns;
          column += 2
        ) {
          context.fillRect(
            x + (left + column) * scale,
            y + (top + row) * scale,
            scale,
            scale,
          );
        }
      }
    }
    context.globalAlpha = 1;
    context.imageSmoothingEnabled = false;
    context.drawImage(sheet, x, y, SHEET_SIDE * scale, SHEET_SIDE * scale);
    context.strokeStyle = ink;
    context.lineWidth = 1;
    if (grid && scale >= GRID_FROM_SCALE) {
      context.globalAlpha = 0.09;
      context.beginPath();
      for (const { area } of regions) {
        const [left, top, columns, rows] = area;
        for (let column = 1; column < columns; column++) {
          const lineX = Math.round(x + (left + column) * scale) + 0.5;
          context.moveTo(lineX, y + top * scale);
          context.lineTo(lineX, y + (top + rows) * scale);
        }
        for (let row = 1; row < rows; row++) {
          const lineY = Math.round(y + (top + row) * scale) + 0.5;
          context.moveTo(x + left * scale, lineY);
          context.lineTo(x + (left + columns) * scale, lineY);
        }
      }
      context.stroke();
    }
    context.globalAlpha = 0.32;
    for (const { area } of regions) {
      const [left, top, columns, rows] = area;
      context.strokeRect(
        Math.round(x + left * scale) + 0.5,
        Math.round(y + top * scale) + 0.5,
        Math.round(columns * scale),
        Math.round(rows * scale),
      );
    }
    if (hover && regionAt(regions, ...hover)) {
      const twin = mirror ? mirroredAt(regions, ...hover) : null;
      context.globalAlpha = 0.9;
      context.lineWidth = 2;
      for (const [pixelX, pixelY] of twin ? [hover, twin] : [hover]) {
        context.strokeRect(
          x + pixelX * scale,
          y + pixelY * scale,
          scale,
          scale,
        );
      }
    }
    context.globalAlpha = 1;
  }, [sheet, revision, regions, grid, mirror, hover, room, view]);

  function pointOf(event: { clientX: number; clientY: number }): Point {
    const box = holder.current?.getBoundingClientRect();
    return [event.clientX - (box?.left ?? 0), event.clientY - (box?.top ?? 0)];
  }

  function press(event: PointerEvent<HTMLDivElement>) {
    event.currentTarget.setPointerCapture(event.pointerId);
    if (moving || PAN_BUTTONS.includes(event.button)) {
      pan.current = { x: event.clientX, y: event.clientY };
      return;
    }
    if (event.button !== 0) return;
    const pixel = pixelAt(view, pointOf(event));
    if (!pixel) return;
    last.current = pixel;
    editor.stroke(null, pixel);
  }

  function move(event: PointerEvent<HTMLDivElement>) {
    const from = pan.current;
    let seen = view;
    if (from) {
      seen = pannedBy(
        view,
        room,
        event.clientX - from.x,
        event.clientY - from.y,
      );
      pan.current = { x: event.clientX, y: event.clientY };
      setZoomed(isFitted(seen, room) ? null : seen);
    }
    const pixel = pixelAt(seen, pointOf(event));
    setHover((shown) =>
      shown?.[0] === pixel?.[0] && shown?.[1] === pixel?.[1] ? shown : pixel,
    );
    if (from || !last.current || !pixel) return;
    if (editor.tool === "pencil" || editor.tool === "eraser") {
      editor.stroke(last.current, pixel);
      last.current = pixel;
    }
  }

  function release() {
    pan.current = null;
    if (last.current) editor.endStroke();
    last.current = null;
  }

  function wheel(event: WheelEvent<HTMLDivElement>) {
    zoomBy(Math.exp(-event.deltaY * ZOOM_PER_NOTCH), pointOf(event));
  }

  const hovered = hover ? regionAt(regions, ...hover) : null;

  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <div
        ref={holder}
        className={cn(
          "relative min-h-0 flex-1 touch-none overflow-hidden",
          moving ? "cursor-grab active:cursor-grabbing" : "cursor-crosshair",
        )}
        onPointerDown={press}
        onPointerMove={move}
        onPointerUp={release}
        onPointerCancel={release}
        onPointerLeave={() => setHover(null)}
        onWheel={wheel}
        onContextMenu={(event) => event.preventDefault()}
      >
        <canvas
          ref={canvas}
          role="img"
          aria-label="The skin as a flat picture, to paint on"
          className="text-foreground absolute inset-0 size-full"
        />
      </div>
      <div className="border-border flex h-10 shrink-0 items-center gap-0.5 border-t pr-2 pl-4">
        <p className="text-muted-foreground min-w-0 flex-1 truncate text-[12.5px]">
          {hovered ? regionLabel(hovered) : PAN_HINT}
        </p>
        <Hint
          text={EDITOR_KEYS.zoomOut.label}
          keys={EDITOR_KEYS.zoomOut.keys}
          side="top"
        >
          <IconButton
            label={EDITOR_KEYS.zoomOut.label}
            className="size-7"
            disabled={zoomed === null}
            onClick={() => zoomBy(1 / ZOOM_STEP)}
          >
            <ZoomOut />
          </IconButton>
        </Hint>
        <span className="text-muted-foreground w-12 text-center text-xs tabular-nums">
          {zoomLabel(view, room)}
        </span>
        <Hint
          text={EDITOR_KEYS.zoomIn.label}
          keys={EDITOR_KEYS.zoomIn.keys}
          side="top"
        >
          <IconButton
            label={EDITOR_KEYS.zoomIn.label}
            className="size-7"
            onClick={() => zoomBy(ZOOM_STEP)}
          >
            <ZoomIn />
          </IconButton>
        </Hint>
        <Hint
          text={EDITOR_KEYS.fit.label}
          keys={EDITOR_KEYS.fit.keys}
          side="top"
        >
          <IconButton
            label={EDITOR_KEYS.fit.label}
            className="size-7"
            disabled={zoomed === null}
            onClick={() => setZoomed(null)}
          >
            <Maximize />
          </IconButton>
        </Hint>
      </div>
    </div>
  );
}

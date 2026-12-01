import { t } from "@lingui/core/macro";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type WheelEvent,
} from "react";
import { cn } from "@createrington/ui";
import { isOpen, type Point } from "@/lib/skin-model/paint";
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
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const ZOOM_PER_NOTCH = 0.0018;
const NO_ROOM: Size = { width: 0, height: 0 };
const PAN_BUTTONS = [1, 2];
const OUTLINED_FROM_SCALE = 5;
const HELD = { cursor: "grabbing" };

interface TextureCanvasProps {
  editor: SkinEditorState;
  moving: boolean;
}

interface Pan {
  x: number;
  y: number;
}

export function TextureCanvas({ editor, moving }: TextureCanvasProps) {
  const holder = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [room, setRoom] = useState<Size>(NO_ROOM);
  const [zoomed, setZoomed] = useState<View | null>(null);
  const last = useRef<Point | null>(null);
  const pan = useRef<Pan | null>(null);
  const [held, setHeld] = useState(false);
  const view = zoomed ?? fittedTo(room);
  const { sheet, revision, regions, grid, focus, marks, changing } = editor;
  const { register, zoomed: tellZoom } = editor;

  useEffect(() => {
    const box = holder.current;
    if (!box) return;
    const measure = () =>
      setRoom({ width: box.clientWidth, height: box.clientHeight });
    measure();
    const resized = new ResizeObserver(measure);
    // The box, never the canvas: sized from its own height the canvas grows without end on a
    // scaled display and freezes the window.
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

  useEffect(() => {
    register("sheet", { zoomBy, frame: () => setZoomed(null) });
    return () => register("sheet", null);
  }, [register, zoomBy]);

  const label = zoomLabel(view, room);
  const framed = zoomed === null;
  useEffect(() => {
    tellZoom("sheet", { label, framed });
  }, [tellZoom, label, framed]);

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
    const style = getComputedStyle(target);
    const ink = style.color;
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
    context.fillStyle = style.backgroundColor;
    context.globalAlpha = 0.74;
    for (const region of regions) {
      if (isOpen(region, focus)) continue;
      const [left, top, columns, rows] = region.area;
      context.fillRect(
        x + left * scale,
        y + top * scale,
        columns * scale,
        rows * scale,
      );
    }
    context.strokeStyle = ink;
    context.lineWidth = 1;
    if (grid && scale >= GRID_FROM_SCALE) {
      context.globalAlpha = 0.09;
      context.beginPath();
      for (const region of regions) {
        if (!isOpen(region, focus)) continue;
        const [left, top, columns, rows] = region.area;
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
    for (const region of regions) {
      const [left, top, columns, rows] = region.area;
      context.globalAlpha = isOpen(region, focus) ? 0.32 : 0.12;
      context.strokeRect(
        Math.round(x + left * scale) + 0.5,
        Math.round(y + top * scale) + 0.5,
        Math.round(columns * scale),
        Math.round(rows * scale),
      );
    }
    context.fillStyle = ink;
    context.globalAlpha = 0.4;
    for (const [pixelX, pixelY] of changing) {
      context.fillRect(x + pixelX * scale, y + pixelY * scale, scale, scale);
    }
    if (scale >= OUTLINED_FROM_SCALE) {
      context.globalAlpha = 0.85;
      for (const [pixelX, pixelY] of changing) {
        context.strokeRect(
          Math.round(x + pixelX * scale) + 0.5,
          Math.round(y + pixelY * scale) + 0.5,
          Math.round(scale) - 1,
          Math.round(scale) - 1,
        );
      }
    }
    context.globalAlpha = 0.9;
    context.lineWidth = 2;
    for (const [pixelX, pixelY] of marks) {
      context.strokeRect(x + pixelX * scale, y + pixelY * scale, scale, scale);
    }
    context.globalAlpha = 1;
  }, [sheet, revision, regions, grid, focus, marks, changing, room, view]);

  function pointOf(event: { clientX: number; clientY: number }): Point {
    const box = holder.current?.getBoundingClientRect();
    return [event.clientX - (box?.left ?? 0), event.clientY - (box?.top ?? 0)];
  }

  function press(event: PointerEvent<HTMLDivElement>) {
    event.currentTarget.setPointerCapture(event.pointerId);
    if (moving || PAN_BUTTONS.includes(event.button)) {
      pan.current = { x: event.clientX, y: event.clientY };
      setHeld(true);
      return;
    }
    if (event.button !== 0) return;
    const pixel = pixelAt(view, pointOf(event));
    if (!pixel) return;
    last.current = pixel;
    editor.press(pixel, event.altKey);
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
    editor.setHover(pixel);
    if (from || !last.current || !pixel) return;
    editor.drag(last.current, pixel);
    last.current = pixel;
  }

  function release() {
    pan.current = null;
    setHeld(false);
    if (last.current) editor.release();
    last.current = null;
  }

  function wheel(event: WheelEvent<HTMLDivElement>) {
    zoomBy(Math.exp(-event.deltaY * ZOOM_PER_NOTCH), pointOf(event));
  }

  return (
    <div
      ref={holder}
      className={cn(
        "relative min-h-0 flex-1 touch-none overflow-hidden",
        moving ? "cursor-grab active:cursor-grabbing" : "cursor-crosshair",
      )}
      style={held ? HELD : undefined}
      onPointerDown={press}
      onPointerMove={move}
      onPointerUp={release}
      onPointerCancel={release}
      onPointerEnter={() => editor.setOver("sheet")}
      onPointerLeave={() => {
        editor.setHover(null);
        editor.setOver(null);
      }}
      onWheel={wheel}
      onContextMenu={(event) => event.preventDefault()}
    >
      <canvas
        ref={canvas}
        role="img"
        aria-label={t`The skin as a flat picture, to paint on`}
        className="text-foreground bg-background absolute inset-0 size-full"
      />
    </div>
  );
}

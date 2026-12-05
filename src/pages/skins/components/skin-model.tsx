import {
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type WheelEvent,
} from "react";
import { cn } from "@createrington/ui";
import { useLatest } from "@/hooks/use-latest";
import { isMotionReduced } from "@/lib/motion";
import type { SkinRenderer } from "@/lib/skin-model/renderer";
import type { SkinVariant } from "@/lib/skins";
import { loadChunk } from "@/lib/ui-log";
import { SkinFigure } from "@/pages/skins/components/skin-figure";

const START = { yaw: -0.5, pitch: 0.12 };
const TURN_PER_SECOND = 0.24;
const TURN_PER_PIXEL = 0.012;
const STEEPEST = 1.2;
const LONGEST_STEP_MS = 100;
const ZOOM_PER_NOTCH = 0.0015;
const CLOSEST = 2.6;
const FURTHEST = 0.6;

interface Drag {
  x: number;
  y: number;
  yaw: number;
  pitch: number;
}

interface SkinModelProps {
  sheet: HTMLCanvasElement | null;
  variant: SkinVariant;
  label: string;
  spinning: boolean;
  revision?: number;
  outer?: boolean;
  zoomable?: boolean;
  onTouch?: () => void;
}

export function SkinModel({
  sheet,
  variant,
  label,
  spinning,
  revision = 0,
  outer = true,
  zoomable = false,
  onTouch,
}: SkinModelProps) {
  const holder = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const pose = useRef({ ...START, zoom: 1 });
  const drag = useRef<Drag | null>(null);
  const stale = useRef(true);
  const [flat, setFlat] = useState(false);
  const [drawn, setDrawn] = useState(false);
  const latest = useLatest({ sheet, variant, spinning, revision, outer });

  useEffect(() => {
    stale.current = true;
  }, [sheet, variant, revision, outer]);

  useEffect(() => {
    let frame = 0;
    let gone = false;
    let renderer: SkinRenderer | null = null;
    let shown: HTMLCanvasElement | null = null;
    let shownRevision = -1;
    let before = performance.now();

    const loop = (now: number) => {
      frame = requestAnimationFrame(loop);
      const passed = Math.min(LONGEST_STEP_MS, now - before);
      before = now;
      const box = holder.current;
      const wanted = latest.current;
      if (!renderer || !box || !wanted.sheet) return;
      if (wanted.spinning && !isMotionReduced()) {
        pose.current.yaw += (passed / 1000) * TURN_PER_SECOND;
        stale.current = true;
      }
      const ratio = window.devicePixelRatio || 1;
      const width = Math.round(box.clientWidth * ratio);
      const height = Math.round(box.clientHeight * ratio);
      if (width === 0 || height === 0) return;
      if (
        renderer.canvas.width !== width ||
        renderer.canvas.height !== height
      ) {
        stale.current = true;
      }
      if (!stale.current) return;
      stale.current = false;
      if (shown !== wanted.sheet || shownRevision !== wanted.revision) {
        renderer.show(wanted.sheet);
        shown = wanted.sheet;
        shownRevision = wanted.revision;
      }
      renderer.draw(
        wanted.variant,
        { ...pose.current, outer: wanted.outer, flat: false },
        width,
        height,
      );
      setDrawn(true);
    };

    loadChunk(() => import("@/lib/skin-model/renderer"))
      .then(({ createSkinRenderer }) => {
        if (gone || !canvas.current) return;
        renderer = createSkinRenderer(canvas.current);
        if (!renderer) {
          setFlat(true);
          return;
        }
        frame = requestAnimationFrame(loop);
      })
      .catch(() => setFlat(true));

    return () => {
      gone = true;
      cancelAnimationFrame(frame);
      renderer?.dispose();
    };
  }, [latest]);

  function start(event: PointerEvent<HTMLDivElement>) {
    onTouch?.();
    drag.current = {
      x: event.clientX,
      y: event.clientY,
      yaw: pose.current.yaw,
      pitch: pose.current.pitch,
    };
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function turn(event: PointerEvent<HTMLDivElement>) {
    const from = drag.current;
    if (!from) return;
    pose.current.yaw = from.yaw + (event.clientX - from.x) * TURN_PER_PIXEL;
    pose.current.pitch = Math.max(
      -STEEPEST,
      Math.min(
        STEEPEST,
        from.pitch + (event.clientY - from.y) * TURN_PER_PIXEL,
      ),
    );
    stale.current = true;
  }

  function stop() {
    drag.current = null;
  }

  function zoom(event: WheelEvent<HTMLDivElement>) {
    pose.current.zoom = Math.max(
      FURTHEST,
      Math.min(
        CLOSEST,
        pose.current.zoom * Math.exp(-event.deltaY * ZOOM_PER_NOTCH),
      ),
    );
    stale.current = true;
  }

  return (
    <div
      ref={holder}
      role="img"
      aria-label={label}
      className={cn(
        "relative min-h-0 flex-1 touch-none",
        !flat && "cursor-grab active:cursor-grabbing",
      )}
      onPointerDown={flat ? undefined : start}
      onPointerMove={flat ? undefined : turn}
      onPointerUp={stop}
      onPointerCancel={stop}
      onWheel={zoomable && !flat ? zoom : undefined}
    >
      {flat ? (
        <SkinFigure
          sheet={sheet}
          variant={variant}
          turned={false}
          className="inset-y-[7%]"
        />
      ) : (
        <canvas
          ref={canvas}
          aria-hidden
          className={cn(
            "absolute inset-0 size-full transition-opacity duration-300 motion-reduce:transition-none",
            !drawn && "opacity-0",
          )}
        />
      )}
    </div>
  );
}

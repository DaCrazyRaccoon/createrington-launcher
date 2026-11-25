import { useEffect, useRef, useState, type PointerEvent } from "react";
import { cn } from "@createrington/ui";
import { useLatest } from "@/hooks/use-latest";
import { isMotionReduced } from "@/lib/motion";
import type { SkinRenderer } from "@/lib/skin-model/renderer";
import type { SkinVariant } from "@/lib/skins";
import { loadChunk } from "@/lib/uiLog";
import { SkinFigure } from "@/pages/skins/components/SkinFigure";

const START = { yaw: -0.5, pitch: 0.12 };
const TURN_PER_SECOND = 0.24;
const TURN_PER_PIXEL = 0.012;
const STEEPEST = 1.2;
const LONGEST_STEP_MS = 100;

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
  onTouch: () => void;
}

export function SkinModel({
  sheet,
  variant,
  label,
  spinning,
  onTouch,
}: SkinModelProps) {
  const holder = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const pose = useRef({ ...START });
  const drag = useRef<Drag | null>(null);
  const stale = useRef(true);
  const [flat, setFlat] = useState(false);
  const latest = useLatest({ sheet, variant, spinning });

  useEffect(() => {
    stale.current = true;
  }, [sheet, variant]);

  useEffect(() => {
    let frame = 0;
    let gone = false;
    let renderer: SkinRenderer | null = null;
    let shown: HTMLCanvasElement | null = null;
    let before = performance.now();

    const loop = (now: number) => {
      frame = requestAnimationFrame(loop);
      const passed = Math.min(LONGEST_STEP_MS, now - before);
      before = now;
      const box = holder.current;
      const { sheet: wanted, variant: arms, spinning: turns } = latest.current;
      if (!renderer || !box || !wanted) return;
      if (turns && !isMotionReduced()) {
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
      if (shown !== wanted) {
        renderer.show(wanted);
        shown = wanted;
      }
      renderer.draw(
        arms,
        { ...pose.current, outer: true, flat: false },
        width,
        height,
      );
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
    onTouch();
    drag.current = {
      x: event.clientX,
      y: event.clientY,
      ...pose.current,
    };
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function turn(event: PointerEvent<HTMLDivElement>) {
    const from = drag.current;
    if (!from) return;
    pose.current = {
      yaw: from.yaw + (event.clientX - from.x) * TURN_PER_PIXEL,
      pitch: Math.max(
        -STEEPEST,
        Math.min(
          STEEPEST,
          from.pitch + (event.clientY - from.y) * TURN_PER_PIXEL,
        ),
      ),
    };
    stale.current = true;
  }

  function stop() {
    drag.current = null;
  }

  return (
    <div
      ref={holder}
      role="img"
      aria-label={label}
      className={cn(
        "relative min-h-0 flex-1 touch-none",
        flat ? "grid place-items-center" : "cursor-grab active:cursor-grabbing",
      )}
      onPointerDown={flat ? undefined : start}
      onPointerMove={flat ? undefined : turn}
      onPointerUp={stop}
      onPointerCancel={stop}
    >
      {flat ? (
        <SkinFigure
          sheet={sheet}
          variant={variant}
          turned={false}
          className="h-[86%]"
        />
      ) : (
        <canvas
          ref={canvas}
          aria-hidden
          className="absolute inset-0 size-full"
        />
      )}
    </div>
  );
}

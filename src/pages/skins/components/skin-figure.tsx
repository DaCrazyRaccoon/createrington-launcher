import { useEffect, useRef, useState } from "react";
import { cn } from "@createrington/ui";
import { isMotionReduced } from "@/lib/motion";
import type { SkinRenderer } from "@/lib/skin-model/renderer";
import {
  drawFront,
  drawTurned,
  fitToScreen,
  turnerNow,
} from "@/lib/skin-model/sheets";
import type { SkinVariant } from "@/lib/skins";

const TURN_MS = 480;
const HALF_TURN = Math.PI;

function eased(part: number): number {
  return part < 0.5 ? 2 * part * part : 1 - (-2 * part + 2) ** 2 / 2;
}

interface SkinFigureProps {
  sheet: HTMLCanvasElement | null;
  variant: SkinVariant;
  turned: boolean;
  className?: string;
}

export function SkinFigure({
  sheet,
  variant,
  turned,
  className,
}: SkinFigureProps) {
  const box = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const shown = useRef(0);
  const [drawn, setDrawn] = useState(false);

  useEffect(() => {
    const target = canvas.current;
    const sized = box.current;
    if (!target || !sized || !sheet) return;
    let frame = 0;
    let current = true;
    const paint = (turner: SkinRenderer | null, yaw: number) => {
      shown.current = yaw;
      fitToScreen(target);
      if (turner) drawTurned(target, turner, sheet, variant, yaw);
      else drawFront(target, sheet, variant);
      setDrawn(true);
    };
    const withTurner = (act: (turner: SkinRenderer | null) => void) => {
      void turnerNow().then((turner) => {
        if (current) act(turner);
      });
    };

    const goal = turned ? HALF_TURN : 0;
    const from = shown.current;
    withTurner((turner) => {
      if (!turner || from === goal || isMotionReduced()) {
        paint(turner, turner ? goal : 0);
        return;
      }
      const started = performance.now();
      const step = (now: number) => {
        const part = Math.min(1, Math.max(0, now - started) / TURN_MS);
        paint(turner, from + (goal - from) * eased(part));
        if (part < 1) frame = requestAnimationFrame(step);
      };
      frame = requestAnimationFrame(step);
    });

    const resized =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(() => {
            withTurner((turner) => paint(turner, shown.current));
          });
    // The box, never the canvas: sized from its own height the canvas grows without end on a
    // scaled display and freezes the window.
    resized?.observe(sized);
    return () => {
      current = false;
      cancelAnimationFrame(frame);
      resized?.disconnect();
    };
  }, [sheet, variant, turned]);

  return (
    <span
      ref={box}
      aria-hidden
      className={cn(
        "absolute left-1/2 aspect-[5/9] -translate-x-1/2",
        className,
      )}
    >
      <canvas
        ref={canvas}
        className={cn(
          "absolute inset-0 size-full transition-opacity duration-300 motion-reduce:transition-none",
          !drawn && "opacity-0",
        )}
      />
    </span>
  );
}

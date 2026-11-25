import { useEffect, useRef } from "react";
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
  const canvas = useRef<HTMLCanvasElement>(null);
  const shown = useRef(0);

  useEffect(() => {
    const target = canvas.current;
    if (!target || !sheet) return;
    let frame = 0;
    let current = true;
    const paint = (turner: SkinRenderer | null, yaw: number) => {
      shown.current = yaw;
      fitToScreen(target);
      if (yaw === 0 || !turner) drawFront(target, sheet, variant);
      else drawTurned(target, turner, sheet, variant, yaw);
    };
    const withTurner = (act: (turner: SkinRenderer | null) => void) => {
      void turnerNow().then((turner) => {
        if (current) act(turner);
      });
    };

    const goal = turned ? HALF_TURN : 0;
    const from = shown.current;
    if (goal === 0 && from === 0) {
      paint(null, 0);
    } else {
      withTurner((turner) => {
        if (!turner || from === goal || isMotionReduced()) {
          paint(turner, goal);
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
    }

    const resized =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(() => {
            if (shown.current === 0) paint(null, 0);
            else withTurner((turner) => paint(turner, shown.current));
          });
    resized?.observe(target);
    return () => {
      current = false;
      cancelAnimationFrame(frame);
      resized?.disconnect();
    };
  }, [sheet, variant, turned]);

  return (
    <canvas
      ref={canvas}
      aria-hidden
      className={cn("aspect-[5/9] [image-rendering:pixelated]", className)}
    />
  );
}

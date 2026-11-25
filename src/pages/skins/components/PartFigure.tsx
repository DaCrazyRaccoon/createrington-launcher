import { useEffect, useRef } from "react";
import { cn } from "@createrington/ui";
import { FIGURE, standingOf } from "@/lib/skin-model/parts";
import { drawParts } from "@/lib/skin-model/sheets";
import type { SkinVariant } from "@/lib/skins";
import { Hint } from "@/components/ui/hint";

interface PartFigureProps {
  sheet: HTMLCanvasElement | null;
  revision: number;
  variant: SkinVariant;
  lit: ReadonlySet<number>;
  dimmed: number;
  ringed?: boolean;
  className?: string;
  labelOf: (part: number) => string;
  onPick: (part: number, more: boolean) => void;
}

const RING_OF_THE_PICKED = "0 0 0 1.5px var(--primary)";

function share(value: number, of: number): string {
  return `${(value / of) * 100}%`;
}

export function PartFigure({
  sheet,
  revision,
  variant,
  lit,
  dimmed,
  ringed = false,
  className,
  labelOf,
  onPick,
}: PartFigureProps) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (!canvas.current || !sheet) return;
    drawParts(canvas.current, sheet, variant, lit, dimmed);
  }, [sheet, revision, variant, lit, dimmed]);

  return (
    <div
      role="group"
      aria-label="Parts of the player"
      className={cn("relative shrink-0", className)}
      style={{ aspectRatio: "1 / 2" }}
    >
      <canvas
        ref={canvas}
        aria-hidden
        width={FIGURE.width}
        height={FIGURE.height}
        className="absolute inset-0 size-full [image-rendering:pixelated]"
      />
      {standingOf(variant).map(([x, y, width, height], part) => (
        <Hint key={part} text={labelOf(part)} side="top">
          <button
            type="button"
            aria-label={labelOf(part)}
            aria-pressed={lit.has(part)}
            className="focus-ring absolute rounded-xs outline-none hover:bg-hover"
            style={{
              boxShadow:
                ringed && lit.has(part) ? RING_OF_THE_PICKED : undefined,
              left: share(x, FIGURE.width),
              top: share(y, FIGURE.height),
              width: share(width, FIGURE.width),
              height: share(height, FIGURE.height),
            }}
            onClick={(event) => onPick(part, event.shiftKey || event.ctrlKey)}
          />
        </Hint>
      ))}
    </div>
  );
}

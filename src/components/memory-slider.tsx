import { cn } from "@createrington/ui";
import type { MemorySettings } from "../lib/game";
import { gigabytes } from "../lib/memory";

interface MemorySliderProps {
  label: string;
  memoryMb: number;
  range: Pick<MemorySettings, "minMb" | "maxMb" | "stepMb">;
  disabled?: boolean;
  className?: string;
  onMove: (memoryMb: number) => void;
  onChoose: (memoryMb: number) => void;
}

export function MemorySlider({
  label,
  memoryMb,
  range,
  disabled,
  className,
  onMove,
  onChoose,
}: MemorySliderProps) {
  return (
    <span
      className={cn(
        "flex items-center gap-2.5",
        disabled && "opacity-40",
        className,
      )}
    >
      <input
        type="range"
        aria-label={label}
        className="accent-primary w-40"
        min={range.minMb}
        max={range.maxMb}
        step={range.stepMb}
        value={memoryMb}
        disabled={disabled}
        onChange={(event) => onMove(Number(event.target.value))}
        onPointerUp={(event) => onChoose(Number(event.currentTarget.value))}
        onKeyUp={(event) => onChoose(Number(event.currentTarget.value))}
      />
      <span className="w-12 text-right tabular-nums">
        {gigabytes(memoryMb)}
      </span>
    </span>
  );
}

import { useRef } from "react";
import { cn, Slider } from "@createrington/ui";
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
  const held = useRef(false);
  const first = (values: number[], then: (memoryMb: number) => void) => {
    const [value] = values;
    if (value !== undefined) then(value);
  };

  return (
    <span
      className={cn(
        "flex items-center gap-2.5",
        disabled && "opacity-50",
        className,
      )}
    >
      <Slider
        aria-label={label}
        className="w-40 data-[disabled]:opacity-100"
        min={range.minMb}
        max={range.maxMb}
        step={range.stepMb}
        value={[memoryMb]}
        disabled={disabled}
        onValueChange={(values) => first(values, onMove)}
        onValueCommit={(values) => {
          if (!held.current) first(values, onChoose);
        }}
        onKeyDown={(event) => {
          held.current = event.repeat;
        }}
        onKeyUp={() => {
          if (held.current) onChoose(memoryMb);
          held.current = false;
        }}
      />
      <span className="w-12 text-right tabular-nums">
        {gigabytes(memoryMb)}
      </span>
    </span>
  );
}

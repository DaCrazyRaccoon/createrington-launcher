import type { MemorySettings } from "@/lib/game";
import { gigabytes } from "@/lib/memory";
import { ValueSlider } from "@/components/ui/value-slider";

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
    <ValueSlider
      label={label}
      value={memoryMb}
      min={range.minMb}
      max={range.maxMb}
      step={range.stepMb}
      show={gigabytes}
      disabled={disabled}
      className={className}
      onMove={onMove}
      onChoose={onChoose}
    />
  );
}

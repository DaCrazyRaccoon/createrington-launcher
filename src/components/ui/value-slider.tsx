import { useRef } from "react";
import { cn, Slider } from "@createrington/ui";

interface ValueSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  show: (value: number) => string;
  disabled?: boolean;
  className?: string;
  onMove: (value: number) => void;
  onChoose: (value: number) => void;
}

export function ValueSlider({
  label,
  value,
  min,
  max,
  step,
  show,
  disabled,
  className,
  onMove,
  onChoose,
}: ValueSliderProps) {
  const held = useRef(false);
  const first = (values: number[], then: (value: number) => void) => {
    const [moved] = values;
    if (moved !== undefined) then(moved);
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
        min={min}
        max={max}
        step={step}
        value={[value]}
        disabled={disabled}
        onValueChange={(values) => first(values, onMove)}
        onValueCommit={(values) => {
          if (!held.current) first(values, onChoose);
        }}
        onKeyDown={(event) => {
          held.current = event.repeat;
        }}
        onKeyUp={() => {
          if (held.current) onChoose(value);
          held.current = false;
        }}
      />
      <span className="w-12 text-right tabular-nums">{show(value)}</span>
    </span>
  );
}

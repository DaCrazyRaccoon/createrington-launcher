import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import { CloseButton } from "./close-button";

interface SelectionBarProps {
  count: number;
  label: string;
  children: ReactNode;
  onClear: () => void;
}

const ON_WHOLE_PIXELS =
  "supports-[left:round(1px,1px)]:left-[round(50%,4px)] supports-[left:round(1px,1px)]:translate-x-[round(-50%,4px)] supports-[width:calc-size(auto,size)]:w-[calc-size(max-content,round(up,size,4px))]";

export function SelectionBar({
  count,
  label,
  children,
  onClear,
}: SelectionBarProps) {
  if (count === 0) return null;

  return (
    <div
      role="toolbar"
      aria-label={label}
      className={cn(
        "absolute bottom-5 left-1/2 z-20 flex h-12 -translate-x-1/2 items-center gap-3 rounded-xl border border-white/15 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] px-[15px] text-sm shadow-lg shadow-black/40",
        ON_WHOLE_PIXELS,
      )}
    >
      <span className="mr-auto font-medium whitespace-nowrap tabular-nums">
        {count} selected
      </span>
      <span aria-hidden className="h-5 w-px bg-white/15" />
      {children}
      <span aria-hidden className="h-5 w-px bg-white/15" />
      <CloseButton label="Clear selection" onClick={onClear} />
    </div>
  );
}

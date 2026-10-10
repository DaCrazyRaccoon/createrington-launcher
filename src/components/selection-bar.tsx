import type { ReactNode } from "react";
import { Button } from "@createrington/ui";
import { X } from "lucide-react";

interface SelectionBarProps {
  count: number;
  label: string;
  children: ReactNode;
  onClear: () => void;
}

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
      className="absolute bottom-5 left-1/2 z-20 flex h-13 -translate-x-1/2 items-center gap-3 rounded-xl border border-white/15 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] pr-2 pl-4 text-sm shadow-lg shadow-black/40"
    >
      <span className="font-medium whitespace-nowrap tabular-nums">
        {count} selected
      </span>
      <span aria-hidden className="h-5 w-px bg-white/15" />
      {children}
      <span aria-hidden className="h-5 w-px bg-white/15" />
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Clear selection"
        className="text-muted-foreground hover:text-foreground"
        onClick={onClear}
      >
        <X />
      </Button>
    </div>
  );
}

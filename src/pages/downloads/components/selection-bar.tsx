import { plural, t } from "@lingui/core/macro";
import type { ReactNode } from "react";
import { CloseButton } from "@/components/ui/close-button";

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
    <div className="pointer-events-none absolute inset-x-0 bottom-5 z-20 flex justify-center">
      <div
        role="toolbar"
        aria-label={label}
        className="pointer-events-auto flex h-13 items-center gap-3 rounded-xl border border-border bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] px-4 text-sm shadow-lg shadow-black/40"
      >
        <span className="font-medium whitespace-nowrap tabular-nums">
          {plural(count, { one: "# selected", other: "# selected" })}
        </span>
        <span aria-hidden className="bg-border h-5 w-px" />
        {children}
        <span aria-hidden className="bg-border h-5 w-px" />
        <CloseButton label={t`Clear selection`} onClick={onClear} />
      </div>
    </div>
  );
}

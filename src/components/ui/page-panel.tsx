import type { ReactNode } from "react";
import { cn } from "@createrington/ui";

interface PagePanelProps {
  label: string;
  overlay?: ReactNode;
  sunken?: boolean;
  children: ReactNode;
}

export function PagePanel({
  label,
  overlay,
  sunken = false,
  children,
}: PagePanelProps) {
  return (
    <section aria-label={label} className="relative flex min-h-0 flex-1">
      <div
        className={cn(
          "border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t",
          sunken ? "bg-background" : "bg-card",
        )}
      >
        {children}
      </div>
      {overlay}
    </section>
  );
}

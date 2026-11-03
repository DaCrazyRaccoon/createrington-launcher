import type { ReactNode } from "react";

interface PagePanelProps {
  label: string;
  overlay?: ReactNode;
  children: ReactNode;
}

export function PagePanel({ label, overlay, children }: PagePanelProps) {
  return (
    <section aria-label={label} className="relative flex min-h-0 flex-1">
      <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
        {children}
      </div>
      {overlay}
    </section>
  );
}

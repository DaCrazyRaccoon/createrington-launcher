import type { ReactNode } from "react";

export function TabCount({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground font-normal tabular-nums">
      {children}
    </span>
  );
}

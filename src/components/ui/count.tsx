import type { ReactNode } from "react";

export function Count({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground font-normal tabular-nums">
      {children}
    </span>
  );
}

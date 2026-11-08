import type { ReactNode } from "react";

export function Muted({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground flex items-center gap-1.5 text-[13px] whitespace-nowrap">
      {children}
    </span>
  );
}

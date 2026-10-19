import type { ReactNode } from "react";
import { DialogHeader } from "@createrington/ui";

export function DialogTop({ children }: { children: ReactNode }) {
  return (
    <DialogHeader className="border-border h-13 shrink-0 flex-row items-center gap-0 border-b pr-12 pl-5 text-left">
      {children}
    </DialogHeader>
  );
}

export function DialogBottom({ children }: { children: ReactNode }) {
  return (
    <div className="border-border flex h-12 shrink-0 items-center gap-1 border-t py-2 pr-3 pl-5">
      {children}
    </div>
  );
}

export function Muted({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground flex items-center gap-1.5 text-[13px] whitespace-nowrap">
      {children}
    </span>
  );
}

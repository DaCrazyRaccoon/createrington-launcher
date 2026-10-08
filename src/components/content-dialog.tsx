import type { ReactNode } from "react";
import { DialogHeader } from "@createrington/ui";

export const DIALOG_FRAME =
  "flex h-[clamp(37.5rem,80vh,52rem)] max-h-[calc(100%-3rem)] w-[clamp(47.5rem,70vw,68rem)] flex-col gap-0 p-0 text-sm outline-none sm:max-w-[calc(100%-2rem)]";

export const TAB_TRIGGER =
  "hover:text-foreground data-[state=active]:border-primary h-full rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none";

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

import type { ReactNode } from "react";
import { cn } from "@createrington/ui";
import type { Status } from "../work";

const DOTS: Record<Status, string> = {
  none: "border-muted-foreground",
  done: "border-success bg-success",
  yours: "border-primary bg-primary",
  problem: "border-destructive bg-destructive",
};
const HEARD: Partial<Record<Status, string>> = {
  yours: "Changed here",
  problem: "Has a problem",
};

export function Dot({ status }: { status: Status }) {
  return (
    <span
      className={cn(
        "mt-1.5 size-2 shrink-0 rounded-full border-[1.5px]",
        DOTS[status],
      )}
    >
      {HEARD[status] && <span className="sr-only">{HEARD[status]}</span>}
    </span>
  );
}

export function Pill({ children }: { children: ReactNode }) {
  return (
    <span className="border-border bg-secondary text-muted-foreground inline-flex h-5 shrink-0 items-center gap-1.5 rounded-full border px-2 text-[11px] leading-none font-medium whitespace-nowrap [&_svg]:size-3">
      {children}
    </span>
  );
}

export function Caption({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground text-[11px] font-semibold tracking-wider uppercase">
      {children}
    </span>
  );
}

export function Count({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground font-normal tabular-nums">
      {children}
    </span>
  );
}

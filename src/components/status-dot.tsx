import { cn } from "@createrington/ui";
import type { StatusTone } from "@/lib/library";

const TONES: Record<StatusTone, string> = {
  ready: "bg-success",
  missing: "bg-muted-foreground",
  busy: "bg-primary",
};

export function StatusDot({ tone }: { tone: StatusTone }) {
  return (
    <span
      aria-hidden
      className={cn("size-1.5 shrink-0 rounded-full", TONES[tone])}
    />
  );
}

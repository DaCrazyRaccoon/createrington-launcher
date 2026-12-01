import { cn, Progress } from "@createrington/ui";
import { percentLabel } from "@/lib/format";
import type { StatusTone } from "@/lib/library";
import { StatusDot } from "@/components/status-dot";

const PERCENT = 100;

interface PackStatusProps {
  tone: StatusTone;
  text: string;
  progress?: number | null;
  highlight?: boolean;
  className?: string;
}

export function PackStatus({
  tone,
  text,
  progress = null,
  highlight = false,
  className,
}: PackStatusProps) {
  return (
    <div
      className={cn(
        "text-muted-foreground flex h-4 min-w-0 items-center gap-1.5 text-xs tabular-nums",
        className,
      )}
    >
      {progress === null ? (
        <>
          <StatusDot tone={tone} />
          <span className={cn("truncate", highlight && "text-primary")}>
            {text}
          </span>
        </>
      ) : (
        <>
          <Progress value={progress} className="h-1 flex-1" />
          <span className="text-foreground/85 w-8 shrink-0 text-right">
            {percentLabel(progress / PERCENT)}
          </span>
        </>
      )}
    </div>
  );
}

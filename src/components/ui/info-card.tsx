import type { ComponentProps, ReactNode } from "react";
import { cn } from "@createrington/ui";

const INFO_CARD = "border-border bg-muted/40 rounded-lg border";

export function InfoCard({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn(INFO_CARD, className)} {...props} />;
}

interface SummaryCardProps {
  icon: ReactNode;
  name: string;
  aside?: string | null;
  line: ReactNode;
  action?: ReactNode;
}

export function SummaryCard({
  icon,
  name,
  aside,
  line,
  action,
}: SummaryCardProps) {
  return (
    <InfoCard className="flex items-center gap-3 p-3 text-sm">
      {icon}
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex min-w-0 items-center gap-2 leading-[18px]">
          <span className="truncate font-medium">{name}</span>
          {aside && (
            <span className="text-muted-foreground shrink-0 text-xs">
              {aside}
            </span>
          )}
        </span>
        <span className="text-muted-foreground flex min-w-0 items-center gap-2 text-xs leading-4">
          {line}
        </span>
      </div>
      {action}
    </InfoCard>
  );
}

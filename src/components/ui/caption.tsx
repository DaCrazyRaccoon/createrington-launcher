import type { ElementType, ReactNode } from "react";
import { cn } from "@createrington/ui";

const CAPTION =
  "text-muted-foreground text-xs font-semibold tracking-wider uppercase";

interface CaptionProps {
  as?: ElementType<{ className?: string; children?: ReactNode }>;
  className?: string;
  children: ReactNode;
}

export function Caption({ as: Tag = "p", className, children }: CaptionProps) {
  return <Tag className={cn(CAPTION, className)}>{children}</Tag>;
}

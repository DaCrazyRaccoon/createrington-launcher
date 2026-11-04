import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";
import { IconButton } from "@/components/ui/icon-button";

const VIEWER_BUTTON =
  "h-7 min-w-7 gap-1.5 px-1.5 text-xs transition-[color,background-color,box-shadow]";

export function ViewerButton({
  className,
  ...props
}: ComponentProps<typeof IconButton>) {
  return <IconButton className={cn(VIEWER_BUTTON, className)} {...props} />;
}

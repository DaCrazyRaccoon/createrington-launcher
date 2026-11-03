import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

const FILTER_BUTTON =
  "border-input bg-input/30 hover:bg-hover data-[state=open]:bg-selected flex h-8 shrink-0 items-center gap-[7px] rounded-md border pr-[9px] pl-2.5 text-[13px] whitespace-nowrap shadow-xs transition-colors outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-[15px] [&_svg:not([class*='text-'])]:text-muted-foreground";

export function FilterButton({
  className,
  type = "button",
  ...props
}: ComponentProps<"button">) {
  return (
    <button type={type} className={cn(FILTER_BUTTON, className)} {...props} />
  );
}

import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

const LOOK =
  "text-muted-foreground inline-flex h-7 min-w-7 shrink-0 items-center justify-center gap-1.5 rounded-md px-1.5 text-xs transition-[color,background-color,box-shadow] outline-none focus-ring disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0 not-aria-pressed:not-aria-expanded:hover:text-foreground not-aria-pressed:not-aria-expanded:hover:bg-hover aria-pressed:bg-selected aria-pressed:text-primary aria-pressed:shadow-sm aria-expanded:bg-selected aria-expanded:text-foreground";

export function ViewerButton({
  className,
  type = "button",
  ...props
}: ComponentProps<"button">) {
  return <button type={type} className={cn(LOOK, className)} {...props} />;
}

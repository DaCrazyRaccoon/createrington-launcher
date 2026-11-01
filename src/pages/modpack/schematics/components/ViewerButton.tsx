import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

const LOOK =
  "text-muted-foreground inline-flex h-7 min-w-7 shrink-0 items-center justify-center gap-1.5 rounded-md px-1.5 text-xs transition-[color,background-color,box-shadow] outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0 not-aria-pressed:not-aria-expanded:hover:text-foreground aria-pressed:bg-white/10 aria-pressed:text-primary aria-pressed:shadow-sm aria-expanded:bg-white/10 aria-expanded:text-foreground";

export function ViewerButton({
  className,
  type = "button",
  ...props
}: ComponentProps<"button">) {
  return <button type={type} className={cn(LOOK, className)} {...props} />;
}

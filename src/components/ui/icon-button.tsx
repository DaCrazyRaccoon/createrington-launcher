import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

const ICON_BUTTON =
  "text-muted-foreground hover:text-foreground focus-ring-inset inline-flex shrink-0 items-center justify-center rounded-md transition-colors outline-none hover:bg-hover disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0";

const SELECTED = "bg-selected text-foreground hover:bg-selected";

interface IconButtonProps extends ComponentProps<"button"> {
  label: string;
  selected?: boolean;
}

export function IconButton({
  label,
  selected,
  className,
  type = "button",
  ...props
}: IconButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      className={cn(ICON_BUTTON, selected && SELECTED, className)}
      {...props}
    />
  );
}

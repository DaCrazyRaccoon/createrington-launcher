import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

const ICON_BUTTON =
  "text-muted-foreground focus-ring-inset inline-flex shrink-0 items-center justify-center rounded-md transition-colors outline-none disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0";

const REST =
  "hover:text-foreground hover:bg-hover aria-expanded:bg-selected aria-expanded:text-foreground";
const SELECTED = "bg-selected text-foreground";
const PRESSED = "bg-selected text-primary shadow-sm";

interface IconButtonProps extends ComponentProps<"button"> {
  label: string;
  selected?: boolean;
  pressed?: boolean;
}

export function IconButton({
  label,
  selected,
  pressed,
  className,
  type = "button",
  ...props
}: IconButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      aria-pressed={pressed}
      className={cn(
        ICON_BUTTON,
        pressed ? PRESSED : selected ? SELECTED : REST,
        className,
      )}
      {...props}
    />
  );
}

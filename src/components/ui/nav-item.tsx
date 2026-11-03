import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

export const NAV_ITEM =
  "text-muted-foreground hover:text-foreground flex h-9 w-full items-center gap-2.5 rounded-md px-2.5 text-left text-[13.5px] font-medium transition-colors hover:bg-hover [&_svg:not([class*='size-'])]:size-4.5";

export const NAV_ITEM_CURRENT = "bg-selected text-foreground hover:bg-selected";

interface NavItemProps extends ComponentProps<"button"> {
  current?: boolean;
}

export function NavItem({
  current,
  className,
  type = "button",
  ...props
}: NavItemProps) {
  return (
    <button
      type={type}
      aria-current={current ? "true" : undefined}
      className={cn(
        NAV_ITEM,
        "focus-ring-inset outline-none",
        current && NAV_ITEM_CURRENT,
        className,
      )}
      {...props}
    />
  );
}

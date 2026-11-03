import type { ComponentProps } from "react";
import { cn } from "@createrington/ui";

const ROW = "flex items-center rounded-md transition-colors hover:bg-hover";
const SELECTED = "bg-selected hover:bg-selected";

interface RowProps extends ComponentProps<"button"> {
  selected?: boolean;
}

export function Row({
  selected,
  className,
  type = "button",
  ...props
}: RowProps) {
  return (
    <button
      type={type}
      className={cn(
        ROW,
        "focus-ring-inset text-left outline-none",
        selected && SELECTED,
        className,
      )}
      {...props}
    />
  );
}

interface RowLabelProps extends ComponentProps<"label"> {
  disabled?: boolean;
}

export function RowLabel({ disabled, className, ...props }: RowLabelProps) {
  return (
    <label
      className={cn(
        disabled ? "flex items-center rounded-md" : cn(ROW, "cursor-pointer"),
        className,
      )}
      {...props}
    />
  );
}

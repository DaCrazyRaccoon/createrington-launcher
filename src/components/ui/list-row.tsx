import type { ComponentProps, HTMLAttributes } from "react";
import { cn } from "@createrington/ui";
import { rowOpening } from "@/lib/row-opening";

const LIST_ROW = "border-border grid h-14 items-center border-b outline-none";
const OPENS =
  "group/art focus-ring-inset cursor-pointer transition-colors hover:bg-hover";

interface ListRowProps extends HTMLAttributes<HTMLElement> {
  as?: "div" | "li";
  label?: string;
  onOpen?: () => void;
}

export function ListRow({
  as: Tag = "div",
  label,
  onOpen,
  className,
  ...props
}: ListRowProps) {
  const opening = onOpen ? rowOpening(onOpen) : undefined;

  return (
    <Tag
      role={opening ? "button" : undefined}
      tabIndex={opening ? 0 : undefined}
      aria-label={opening ? label : undefined}
      className={cn(LIST_ROW, opening && OPENS, className)}
      onClick={opening?.onClick}
      onKeyDown={opening?.onKeyDown}
      {...props}
    />
  );
}

interface ListRowButtonProps extends ComponentProps<"button"> {
  label: string;
}

export function ListRowButton({
  label,
  className,
  type = "button",
  ...props
}: ListRowButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      className={cn(LIST_ROW, OPENS, "w-full text-left", className)}
      {...props}
    />
  );
}

import type {
  ComponentProps,
  HTMLAttributes,
  KeyboardEvent,
  MouseEvent,
} from "react";
import { cn } from "@createrington/ui";

const INTERACTIVE = "button, a, [role=menuitem]";

const LIST_ROW =
  "border-border/60 grid h-14 items-center border-b outline-none";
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
  const opens = onOpen !== undefined;

  function click(event: MouseEvent<HTMLElement>) {
    if ((event.target as Element).closest(INTERACTIVE)) return;
    onOpen?.();
  }

  function keyDown(event: KeyboardEvent<HTMLElement>) {
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onOpen?.();
    }
  }

  return (
    <Tag
      role={opens ? "button" : undefined}
      tabIndex={opens ? 0 : undefined}
      aria-label={opens ? label : undefined}
      className={cn(LIST_ROW, opens && OPENS, className)}
      onClick={opens ? click : undefined}
      onKeyDown={opens ? keyDown : undefined}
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

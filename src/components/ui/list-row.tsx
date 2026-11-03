import type { ComponentProps, KeyboardEvent, MouseEvent } from "react";
import { cn } from "@createrington/ui";

const INTERACTIVE = "button, a, [role=menuitem]";

interface ListRowProps extends ComponentProps<"div"> {
  label?: string;
  onOpen?: () => void;
}

export function ListRow({ label, onOpen, className, ...props }: ListRowProps) {
  const opens = onOpen !== undefined;

  function click(event: MouseEvent<HTMLDivElement>) {
    if ((event.target as Element).closest(INTERACTIVE)) return;
    onOpen?.();
  }

  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onOpen?.();
    }
  }

  return (
    <div
      role={opens ? "button" : undefined}
      tabIndex={opens ? 0 : undefined}
      aria-label={opens ? label : undefined}
      className={cn(
        "group/art border-border/60 grid h-14 items-center border-b outline-none",
        opens &&
          "focus-ring-inset cursor-pointer transition-colors hover:bg-hover",
        className,
      )}
      onClick={opens ? click : undefined}
      onKeyDown={opens ? keyDown : undefined}
      {...props}
    />
  );
}

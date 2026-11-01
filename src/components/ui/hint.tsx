import { useState, type FocusEvent, type ReactElement } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@createrington/ui";

interface HintProps {
  text: string;
  keys?: string;
  side: "top" | "right" | "bottom" | "left";
  when?: () => boolean;
  children: ReactElement;
}

const WINDOW_EDGE_GAP_PX = 6;

let focusMovesByKeyboard = false;

function trackTab(event: KeyboardEvent) {
  if (event.key !== "Tab") return;
  if (event.altKey || event.ctrlKey || event.metaKey) return;
  focusMovesByKeyboard = true;
}

document.addEventListener("keydown", trackTab, true);
document.addEventListener(
  "pointerdown",
  () => (focusMovesByKeyboard = false),
  true,
);

function skipFocusWithoutKeyboard(event: FocusEvent<HTMLElement>) {
  if (!focusMovesByKeyboard) event.preventDefault();
}

export function Hint({ text, keys, side, when, children }: HintProps) {
  const [open, setOpen] = useState(false);

  return (
    <Tooltip
      open={open}
      disableHoverableContent
      onOpenChange={(next) => setOpen(next && (when?.() ?? true))}
    >
      <TooltipTrigger asChild onFocus={skipFocusWithoutKeyboard}>
        {children}
      </TooltipTrigger>
      <TooltipContent
        side={side}
        collisionPadding={WINDOW_EDGE_GAP_PX}
        className="pointer-events-none z-70 max-w-64 wrap-anywhere"
      >
        {text}
        {keys && (
          <kbd className="ml-1.5 inline-block rounded border border-current/20 bg-current/10 px-1 font-mono text-[11px] leading-4">
            {keys}
          </kbd>
        )}
      </TooltipContent>
    </Tooltip>
  );
}

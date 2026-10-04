import { useState, type FocusEvent, type ReactElement } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@createrington/ui";

interface HintProps {
  text: string;
  side: "top" | "right" | "bottom" | "left";
  when?: () => boolean;
  children: ReactElement;
}

const WINDOW_EDGE_GAP_PX = 6;

let keyboardInUse = false;

document.addEventListener("keydown", () => (keyboardInUse = true), true);
document.addEventListener("pointerdown", () => (keyboardInUse = false), true);

function skipFocusWithoutKeyboard(event: FocusEvent<HTMLElement>) {
  if (!keyboardInUse) event.preventDefault();
}

export function Hint({ text, side, when, children }: HintProps) {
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
        className="pointer-events-none z-70 max-w-64"
      >
        {text}
      </TooltipContent>
    </Tooltip>
  );
}

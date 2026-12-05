import { useState, type FocusEvent, type ReactElement } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@createrington/ui";
import { isFocusByKeyboard } from "@/lib/keyboard-focus";

interface HintProps {
  text: string;
  keys?: string;
  side: "top" | "right" | "bottom" | "left";
  when?: () => boolean;
  children: ReactElement;
}

const WINDOW_EDGE_GAP_PX = 6;

function skipFocusWithoutKeyboard(event: FocusEvent<HTMLElement>) {
  if (!isFocusByKeyboard()) event.preventDefault();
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
        {/* z-10: the arrow is drawn after the text and would cut off the text's descenders. */}
        {keys ? (
          <span className="relative z-10 inline-flex items-center gap-1.5 align-top">
            {text}
            <kbd className="inline-flex h-4 items-center rounded border border-current/20 bg-current/10 px-1 font-mono text-[11px] leading-none">
              {keys}
            </kbd>
          </span>
        ) : (
          <span className="relative z-10">{text}</span>
        )}
      </TooltipContent>
    </Tooltip>
  );
}

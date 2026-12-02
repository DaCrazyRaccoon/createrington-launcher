import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import type { MenuPoint } from "@/lib/menu-point";

interface ContextMenuProps {
  at: MenuPoint | null;
  label: string;
  onClose: () => void;
  children: ReactNode;
}

export function ContextMenu({
  at,
  label,
  onClose,
  children,
}: ContextMenuProps) {
  const open = at !== null;
  const content = useRef<HTMLDivElement>(null);
  const shown = useLastShown(at);
  const [opening, setOpening] = useState({ at: shown, count: 0 });
  if (shown !== opening.at) {
    setOpening({ at: shown, count: opening.count + 1 });
  }

  useEffect(() => {
    if (!open) return;
    const holdStill = (event: Event) => {
      const inside =
        event.target instanceof Node && content.current?.contains(event.target);
      if (!inside && event.cancelable) event.preventDefault();
    };
    // Without passive: false the WebView takes a wheel listener on window as passive and
    // ignores preventDefault.
    const options = { capture: true, passive: false };
    window.addEventListener("wheel", holdStill, options);
    window.addEventListener("touchmove", holdStill, options);
    return () => {
      window.removeEventListener("wheel", holdStill, options);
      window.removeEventListener("touchmove", holdStill, options);
    };
  }, [open]);

  return (
    <DropdownMenu
      key={opening.count}
      modal={false}
      open={open}
      onOpenChange={(opened) => !opened && onClose()}
    >
      <DropdownMenuTrigger asChild>
        <span
          aria-hidden
          tabIndex={-1}
          className="pointer-events-none fixed size-0"
          style={{ left: shown?.x ?? 0, top: shown?.y ?? 0 }}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        ref={content}
        aria-label={label}
        side="bottom"
        align="start"
        sideOffset={2}
        collisionPadding={8}
        className="min-w-48"
        onCloseAutoFocus={(event) => event.preventDefault()}
      >
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

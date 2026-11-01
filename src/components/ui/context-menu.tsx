import { useState, type ReactNode } from "react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@createrington/ui";
import type { MenuPoint } from "@/lib/menuPoint";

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
  const [last, setLast] = useState(at);
  if (at && at !== last) setLast(at);
  const shown = at ?? last;

  return (
    <DropdownMenu
      modal={false}
      open={at !== null}
      onOpenChange={(open) => !open && onClose()}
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

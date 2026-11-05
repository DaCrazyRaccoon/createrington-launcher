import type { ReactNode } from "react";
import { Button } from "@createrington/ui";
import { Hint } from "@/components/ui/hint";

const BUSY_HINT = "Not while a game runs or a download is on";

interface BusyButtonProps {
  busy: boolean;
  working: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}

export function BusyButton({
  busy,
  working,
  disabled,
  onClick,
  children,
}: BusyButtonProps) {
  return (
    <Hint text={BUSY_HINT} side="top" when={() => busy}>
      <Button
        variant="outline"
        size="sm"
        className="mb-1 aria-disabled:opacity-50"
        disabled={working || disabled}
        aria-disabled={busy || undefined}
        onClick={busy ? undefined : onClick}
      >
        {children}
      </Button>
    </Hint>
  );
}

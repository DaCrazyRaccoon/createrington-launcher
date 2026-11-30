import type { ReactNode } from "react";
import { Blocked } from "@/components/ui/blocked";
import { SettingAction } from "@/components/ui/setting-rows";

const BUSY_HINT = "Wait for the game and downloads to finish";

interface BusyButtonProps {
  label: string;
  busy: boolean;
  working: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}

export function BusyButton({
  label,
  busy,
  working,
  disabled,
  onClick,
  children,
}: BusyButtonProps) {
  return (
    <Blocked reason={busy ? BUSY_HINT : null}>
      <SettingAction
        label={label}
        disabled={working || disabled}
        onClick={onClick}
      >
        {children}
      </SettingAction>
    </Blocked>
  );
}

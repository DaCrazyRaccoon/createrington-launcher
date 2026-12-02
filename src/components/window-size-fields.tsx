import type { RefObject } from "react";
import { t } from "@lingui/core/macro";
import { Input } from "@createrington/ui";
import { GAMES_OWN_SIZE } from "@/lib/game-window";

interface WindowSizeFieldsProps {
  width: string;
  height: string;
  disabled: boolean;
  problem: boolean;
  widthRef?: RefObject<HTMLInputElement | null>;
  onChange: (side: "width" | "height", value: string) => void;
}

const FIELD = "h-8 w-24 text-xs tabular-nums md:text-xs";

export function WindowSizeFields({
  width,
  height,
  disabled,
  problem,
  widthRef,
  onChange,
}: WindowSizeFieldsProps) {
  return (
    <div className="flex items-center gap-2">
      <Input
        ref={widthRef}
        aria-label={t`Width`}
        aria-invalid={problem || undefined}
        inputMode="numeric"
        className={FIELD}
        placeholder={disabled ? undefined : String(GAMES_OWN_SIZE.width)}
        value={width}
        disabled={disabled}
        onChange={(event) => onChange("width", event.target.value)}
      />
      <span className="text-muted-foreground text-xs">{"×"}</span>
      <Input
        aria-label={t`Height`}
        aria-invalid={problem || undefined}
        inputMode="numeric"
        className={FIELD}
        placeholder={disabled ? undefined : String(GAMES_OWN_SIZE.height)}
        value={height}
        disabled={disabled}
        onChange={(event) => onChange("height", event.target.value)}
      />
      <span className="text-muted-foreground text-xs">px</span>
    </div>
  );
}

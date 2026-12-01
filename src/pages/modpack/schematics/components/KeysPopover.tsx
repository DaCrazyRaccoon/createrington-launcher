import { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@createrington/ui";
import { CircleHelp } from "lucide-react";
import { i18n } from "@lingui/core";
import { VIEWER_KEYS, viewerKeyRows, type KeyRow } from "@/lib/viewerKeys";
import { ViewerButton } from "@/pages/modpack/schematics/components/ViewerButton";
import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

interface KeysPopoverProps {
  mode: CameraMode;
  disabled: boolean;
}

const MOVES: Record<CameraMode, KeyRow[]> = {
  orbit: [
    { what: "Rotate", keys: "Drag" },
    { what: "Zoom", keys: "Scroll" },
  ],
  flight: [
    { what: "Start", keys: "Click" },
    { what: "Move", keys: "W A S D" },
    { what: "Up and down", keys: "Space, Shift" },
    { what: "Sprint", keys: "Ctrl" },
    { what: "Speed", keys: "Scroll" },
    { what: "Stop", keys: "Esc" },
  ],
  walk: [
    { what: "Start", keys: "Click" },
    { what: "Walk", keys: "W A S D" },
    { what: "Jump", keys: "Space" },
    { what: "Sprint", keys: "Ctrl" },
    { what: "Sneak", keys: "Shift" },
    { what: "Stop", keys: "Esc" },
  ],
};

function KeyRows({ rows }: { rows: KeyRow[] }) {
  return (
    <dl className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1.5">
      {rows.map(({ what, keys }) => (
        <div key={what} className="contents">
          <dt className="text-muted-foreground">{what}</dt>
          <dd className="bg-secondary rounded px-1.5 py-px text-center whitespace-nowrap tabular-nums">
            {keys}
          </dd>
        </div>
      ))}
    </dl>
  );
}

export function KeysPopover({ mode, disabled }: KeysPopoverProps) {
  const [open, setOpen] = useState(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <div className="bg-background/85 flex h-8 items-center ring-edge rounded-lg p-0.5 ring-1">
        <PopoverTrigger asChild>
          <ViewerButton label="Keys" selected={open} disabled={disabled}>
            <CircleHelp />
          </ViewerButton>
        </PopoverTrigger>
      </div>
      <PopoverContent
        side="bottom"
        align="start"
        className="flex w-64 flex-col gap-3 p-3 text-xs"
      >
        <span className="font-semibold">{i18n._(VIEWER_KEYS[mode].label)}</span>
        <KeyRows rows={MOVES[mode]} />
        <span className="bg-border h-px" />
        <KeyRows rows={viewerKeyRows()} />
      </PopoverContent>
    </Popover>
  );
}

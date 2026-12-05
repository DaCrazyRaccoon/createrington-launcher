import { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@createrington/ui";
import { CircleHelp } from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { VIEWER_KEYS, viewerKeyRows, type KeyRow } from "@/lib/viewer-keys";
import { ViewerButton } from "@/pages/modpack/schematics/components/viewer-button";
import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

interface KeysPopoverProps {
  mode: CameraMode;
  disabled: boolean;
}

function moveRowsOf(mode: CameraMode): KeyRow[] {
  const drag = t({ message: "Drag", context: "Mouse gesture" });
  const scroll = t({ message: "Scroll", context: "Mouse gesture" });
  const click = t({ message: "Click", context: "Mouse gesture" });
  const start = t({
    message: "Start",
    comment: "Keys list: a click starts flying or walking",
  });
  const stop = t({
    message: "Stop",
    context: "Keys list",
    comment: "Keys list: Esc stops flying or walking",
  });
  switch (mode) {
    case "orbit":
      return [
        { what: t`Rotate`, keys: drag },
        { what: t`Zoom`, keys: scroll },
      ];
    case "flight":
      return [
        { what: start, keys: click },
        { what: t`Move`, keys: "W A S D" },
        { what: t`Up and down`, keys: "Space, Shift" },
        { what: t`Sprint`, keys: "Ctrl" },
        { what: t`Speed`, keys: scroll },
        { what: stop, keys: "Esc" },
      ];
    case "walk":
      return [
        { what: start, keys: click },
        { what: t({ message: "Walk", context: "Keys list" }), keys: "W A S D" },
        { what: t`Jump`, keys: "Space" },
        { what: t`Sprint`, keys: "Ctrl" },
        { what: t`Sneak`, keys: "Shift" },
        { what: stop, keys: "Esc" },
      ];
  }
}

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
          <ViewerButton
            label={t({
              message: "Keys",
              comment: "Button: shows the keys of the schematic viewer",
            })}
            selected={open}
            disabled={disabled}
          >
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
        <KeyRows rows={moveRowsOf(mode)} />
        <span className="bg-border h-px" />
        <KeyRows rows={viewerKeyRows()} />
      </PopoverContent>
    </Popover>
  );
}

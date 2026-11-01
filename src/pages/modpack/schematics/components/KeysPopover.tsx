import {
  Button,
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@createrington/ui";
import { CircleHelp } from "lucide-react";
import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

interface KeysPopoverProps {
  mode: CameraMode;
  disabled: boolean;
}

const TITLES: Record<CameraMode, string> = {
  orbit: "Orbit",
  flight: "Fly",
  walk: "Walk",
};

const MOVES: Record<CameraMode, [string, string][]> = {
  orbit: [
    ["Turn", "Drag"],
    ["Zoom", "Scroll"],
  ],
  flight: [
    ["Take the controls", "Click"],
    ["Move", "W A S D"],
    ["Up and down", "Space, Shift"],
    ["Sprint", "Ctrl"],
    ["Speed", "Scroll"],
    ["Let go", "Esc"],
  ],
  walk: [
    ["Take the controls", "Click"],
    ["Walk", "W A S D"],
    ["Jump", "Space"],
    ["Sprint", "Ctrl"],
    ["Sneak", "Shift"],
    ["Let go", "Esc"],
  ],
};

const VIEWER: [string, string][] = [
  ["Play or pause", "Space"],
  ["Layer down or up", "[ ]"],
  ["Orbit, Fly, Walk", "1 2 3"],
  ["Drag, Pick", "H V"],
  ["Lighting", "L"],
  ["Capture", "C"],
  ["Reset", "R"],
];

function KeyRows({ rows }: { rows: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1.5">
      {rows.map(([what, keys]) => (
        <div key={what} className="contents">
          <dt className="text-muted-foreground">{what}</dt>
          <dd className="rounded bg-white/8 px-1.5 py-px text-center whitespace-nowrap tabular-nums">
            {keys}
          </dd>
        </div>
      ))}
    </dl>
  );
}

export function KeysPopover({ mode, disabled }: KeysPopoverProps) {
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Keys"
          className="bg-background/85 text-muted-foreground size-8 rounded-lg ring-1 ring-white/8 aria-expanded:text-foreground"
          disabled={disabled}
        >
          <CircleHelp />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        side="bottom"
        align="start"
        className="flex w-64 flex-col gap-3 p-3 text-xs"
      >
        <span className="font-semibold">{TITLES[mode]}</span>
        <KeyRows rows={MOVES[mode]} />
        <span className="h-px bg-white/8" />
        <KeyRows rows={VIEWER} />
      </PopoverContent>
    </Popover>
  );
}

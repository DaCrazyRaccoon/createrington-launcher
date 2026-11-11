import { Tabs, TabsList } from "@createrington/ui";
import {
  Footprints,
  Hand,
  MousePointer2,
  Orbit,
  Plane,
  type LucideIcon,
} from "lucide-react";
import { Hint } from "@/components/ui/hint";
import { SegmentTab } from "@/components/ui/tabs";
import { KeysPopover } from "@/pages/modpack/schematics/components/KeysPopover";
import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

export type Tool = "drag" | "pick";

interface IconTab<Id> {
  id: Id;
  label: string;
  key: string;
  icon: LucideIcon;
}

const MODES: IconTab<CameraMode>[] = [
  { id: "orbit", label: "Orbit", key: "1", icon: Orbit },
  { id: "flight", label: "Fly", key: "2", icon: Plane },
  { id: "walk", label: "Walk", key: "3", icon: Footprints },
];

const TOOLS: IconTab<Tool>[] = [
  { id: "drag", label: "Drag", key: "H", icon: Hand },
  { id: "pick", label: "Pick", key: "V", icon: MousePointer2 },
];

const ICON_TAB =
  "w-7 px-0 not-aria-selected:hover:text-foreground not-aria-selected:hover:bg-hover aria-selected:bg-selected aria-selected:text-primary aria-selected:shadow-sm";

interface ViewerToolbarProps {
  mode: CameraMode;
  tool: Tool;
  ready: boolean;
  onMode: (mode: CameraMode) => void;
  onTool: (tool: Tool) => void;
}

export function ViewerToolbar({
  mode,
  tool,
  ready,
  onMode,
  onTool,
}: ViewerToolbarProps) {
  return (
    <div className="absolute top-2 left-2 flex items-center gap-1.5">
      <Tabs
        value={mode}
        className="contents"
        onValueChange={(next) => onMode(next as CameraMode)}
      >
        <TabsList
          aria-label="How to move"
          className="bg-background/85 h-8 p-0.5 ring-1 ring-edge"
        >
          {MODES.map(({ id, label, key, icon: Icon }) => (
            <Hint key={id} text={label} keys={key} side="bottom">
              <SegmentTab
                value={id}
                aria-label={label}
                className={ICON_TAB}
                disabled={!ready}
              >
                <Icon />
              </SegmentTab>
            </Hint>
          ))}
        </TabsList>
      </Tabs>
      <Tabs
        value={tool}
        className="contents"
        onValueChange={(next) => onTool(next as Tool)}
      >
        <TabsList
          aria-label="What a click does"
          className="bg-background/85 h-8 p-0.5 ring-1 ring-edge"
        >
          {TOOLS.map(({ id, label, key, icon: Icon }) => (
            <Hint key={id} text={label} keys={key} side="bottom">
              <SegmentTab
                value={id}
                aria-label={label}
                className={ICON_TAB}
                disabled={!ready || mode !== "orbit"}
              >
                <Icon />
              </SegmentTab>
            </Hint>
          ))}
        </TabsList>
      </Tabs>
      <KeysPopover mode={mode} disabled={!ready} />
    </div>
  );
}

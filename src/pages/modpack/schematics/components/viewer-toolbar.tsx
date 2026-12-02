import { TabsList } from "@createrington/ui";
import {
  Footprints,
  Hand,
  MousePointer2,
  Orbit,
  Plane,
  type LucideIcon,
} from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { VIEWER_KEYS } from "@/lib/viewer-keys";
import { Hint } from "@/components/ui/hint";
import { SegmentTab, Tabs } from "@/components/ui/tabs";
import { KeysPopover } from "@/pages/modpack/schematics/components/keys-popover";
import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

export type Tool = "drag" | "pick";

interface IconTab<Id> {
  id: Id;
  icon: LucideIcon;
}

const MODES: IconTab<CameraMode>[] = [
  { id: "orbit", icon: Orbit },
  { id: "flight", icon: Plane },
  { id: "walk", icon: Footprints },
];

const TOOLS: IconTab<Tool>[] = [
  { id: "drag", icon: Hand },
  { id: "pick", icon: MousePointer2 },
];

// By aria-selected: the Hint around a tab overwrites its data-state, so a data-[state=active]
// style never applies.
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
      <Tabs value={mode} className="contents" onValueChange={onMode}>
        <TabsList
          aria-label={t`How to move`}
          className="bg-background/85 h-8 p-0.5 ring-1 ring-edge"
        >
          {MODES.map(({ id, icon: Icon }) => (
            <Hint
              key={id}
              text={i18n._(VIEWER_KEYS[id].label)}
              keys={VIEWER_KEYS[id].shown}
              side="bottom"
            >
              <SegmentTab
                value={id}
                aria-label={i18n._(VIEWER_KEYS[id].label)}
                className={ICON_TAB}
                disabled={!ready}
              >
                <Icon />
              </SegmentTab>
            </Hint>
          ))}
        </TabsList>
      </Tabs>
      <Tabs value={tool} className="contents" onValueChange={onTool}>
        <TabsList
          aria-label={t`What a click does`}
          className="bg-background/85 h-8 p-0.5 ring-1 ring-edge"
        >
          {TOOLS.map(({ id, icon: Icon }) => (
            <Hint
              key={id}
              text={i18n._(VIEWER_KEYS[id].label)}
              keys={VIEWER_KEYS[id].shown}
              side="bottom"
            >
              <SegmentTab
                value={id}
                aria-label={i18n._(VIEWER_KEYS[id].label)}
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

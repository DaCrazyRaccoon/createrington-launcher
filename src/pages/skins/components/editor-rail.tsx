import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import {
  Eraser,
  FlipHorizontal2,
  Grid3x3,
  Moon,
  PaintBucket,
  Pencil,
  Pipette,
  Replace,
  Sun,
  type LucideIcon,
} from "lucide-react";
import { EDITOR_KEYS, TOOLS } from "@/lib/skin-model/editor-keys";
import type { Tool } from "@/lib/skin-model/paint";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const TOOL_ICONS: Record<Tool, LucideIcon> = {
  pencil: Pencil,
  eraser: Eraser,
  fill: PaintBucket,
  pick: Pipette,
  replace: Replace,
  lighten: Sun,
  darken: Moon,
};

export function EditorRail({ editor }: { editor: SkinEditorState }) {
  return (
    <div
      role="toolbar"
      aria-label={t`Tools`}
      aria-orientation="vertical"
      className="border-border flex w-12 shrink-0 flex-col items-center gap-1 border-r py-2"
    >
      {TOOLS.map(({ tool, label, keys }) => {
        const Icon = TOOL_ICONS[tool];
        return (
          <Hint key={tool} text={i18n._(label)} keys={keys} side="right">
            <IconButton
              label={i18n._(label)}
              selected={editor.tool === tool}
              aria-pressed={editor.tool === tool}
              className="size-8"
              onClick={() => editor.setTool(tool)}
            >
              <Icon />
            </IconButton>
          </Hint>
        );
      })}
      <span aria-hidden className="bg-border my-1 h-px w-6" />
      <Hint
        text={i18n._(EDITOR_KEYS.mirror.label)}
        keys={EDITOR_KEYS.mirror.keys}
        side="right"
      >
        <IconButton
          label={i18n._(EDITOR_KEYS.mirror.label)}
          pressed={editor.mirror}
          className="size-8"
          onClick={editor.toggleMirror}
        >
          <FlipHorizontal2 />
        </IconButton>
      </Hint>
      <Hint
        text={i18n._(EDITOR_KEYS.grid.label)}
        keys={EDITOR_KEYS.grid.keys}
        side="right"
      >
        <IconButton
          label={i18n._(EDITOR_KEYS.grid.label)}
          pressed={editor.grid}
          className="size-8"
          onClick={editor.toggleGrid}
        >
          <Grid3x3 />
        </IconButton>
      </Hint>
    </div>
  );
}

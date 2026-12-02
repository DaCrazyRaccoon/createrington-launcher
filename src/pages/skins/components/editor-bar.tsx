import { i18n } from "@lingui/core";
import { Maximize, ZoomIn, ZoomOut } from "lucide-react";
import { EDITOR_KEYS, ZOOM_STEP } from "@/lib/skin-model/editor-keys";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

export function EditorBar({ editor }: { editor: SkinEditorState }) {
  const { zooms, stage } = editor;

  return (
    <div className="border-border flex h-10 shrink-0 items-center gap-0.5 border-t pr-2 pl-4">
      <p className="text-muted-foreground min-w-0 flex-1 truncate text-[12.5px]">
        {editor.line}
      </p>
      <Hint
        text={i18n._(EDITOR_KEYS.zoomOut.label)}
        keys={EDITOR_KEYS.zoomOut.keys}
        side="top"
      >
        <IconButton
          label={i18n._(EDITOR_KEYS.zoomOut.label)}
          className="size-7"
          disabled={zooms[stage].framed}
          onClick={() => editor.zoomBy(1 / ZOOM_STEP)}
        >
          <ZoomOut />
        </IconButton>
      </Hint>
      <span className="text-muted-foreground w-12 text-center text-xs tabular-nums">
        {zooms[stage].label}
      </span>
      <Hint
        text={i18n._(EDITOR_KEYS.zoomIn.label)}
        keys={EDITOR_KEYS.zoomIn.keys}
        side="top"
      >
        <IconButton
          label={i18n._(EDITOR_KEYS.zoomIn.label)}
          className="size-7"
          onClick={() => editor.zoomBy(ZOOM_STEP)}
        >
          <ZoomIn />
        </IconButton>
      </Hint>
      <Hint
        text={i18n._(EDITOR_KEYS.fit.label)}
        keys={EDITOR_KEYS.fit.keys}
        side="top"
      >
        <IconButton
          label={i18n._(EDITOR_KEYS.fit.label)}
          className="size-7"
          disabled={zooms.sheet.framed && zooms.model.framed}
          onClick={editor.frameAll}
        >
          <Maximize />
        </IconButton>
      </Hint>
    </div>
  );
}

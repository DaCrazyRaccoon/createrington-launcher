import { useRef, useState, type KeyboardEvent } from "react";
import { Button } from "@createrington/ui";
import { Download, Redo2, Undo2 } from "lucide-react";
import { EDITOR_KEYS, editorActionOf } from "@/lib/skin-model/editorKeys";
import { imageOf, type SkinVariant } from "@/lib/skins";
import { isTypingIn } from "@/lib/viewerKeys";
import { Blocked } from "@/components/ui/blocked";
import { CloseButton } from "@/components/ui/close-button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { ViewerShell } from "@/components/viewer-shell/viewer-shell";
import { EditorRail } from "@/pages/skins/components/EditorRail";
import { EditorSide } from "@/pages/skins/components/EditorSide";
import {
  TextureCanvas,
  type TextureView,
} from "@/pages/skins/components/TextureCanvas";
import { useSkinEditor } from "@/pages/skins/hooks/use-skin-editor";
import type { Painted } from "@/pages/skins/hooks/use-skins";

interface SkinEditorProps {
  name: string;
  start: Uint8ClampedArray;
  variant: SkinVariant;
  blocked: string | null;
  busy: boolean;
  onKeep: (painted: Painted) => Promise<boolean>;
  onWear: (painted: Painted) => Promise<{ kept: boolean; worn: boolean }>;
  onExport: (painted: Painted) => void;
  onClose: () => void;
}

export function SkinEditor({
  name,
  start,
  variant,
  blocked,
  busy,
  onKeep,
  onWear,
  onExport,
  onClose,
}: SkinEditorProps) {
  const editor = useSkinEditor(start, variant);
  const texture = useRef<TextureView>(null);
  const [moving, setMoving] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const painted = (): Painted => ({
    image: imageOf(editor.image()),
    variant: editor.variant,
  });

  function close() {
    if (editor.dirty) setLeaving(true);
    else onClose();
  }

  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (isTypingIn(event.target) || leaving) return;
    if (event.key === " ") {
      if (!(event.target instanceof HTMLButtonElement)) setMoving(true);
      return;
    }
    const action = editorActionOf(event);
    if (!action) return;
    event.preventDefault();
    if (action.act === "tool") editor.setTool(action.tool);
    else if (action.act === "mirror") editor.toggleMirror();
    else if (action.act === "grid") editor.toggleGrid();
    else if (action.act === "undo") editor.undo();
    else if (action.act === "redo") editor.redo();
    else if (action.act === "zoom-in") texture.current?.zoomIn();
    else if (action.act === "zoom-out") texture.current?.zoomOut();
    else texture.current?.fit();
  }

  function keyUp(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === " ") setMoving(false);
  }

  return (
    <ViewerShell
      label="Skin editor"
      previous={null}
      next={null}
      onClose={close}
      layered={leaving}
      onKeyDown={keyDown}
      onKeyUp={keyUp}
    >
      <header className="border-border flex h-13 shrink-0 items-center gap-1 border-b px-6">
        <h1 className="text-base font-semibold">Edit skin</h1>
        <span className="text-muted-foreground ml-2.5 min-w-0 flex-1 truncate text-[12.5px]">
          {name}
        </span>
        <Hint
          text={EDITOR_KEYS.undo.label}
          keys={EDITOR_KEYS.undo.keys}
          side="bottom"
        >
          <IconButton
            label={EDITOR_KEYS.undo.label}
            className="size-8"
            disabled={!editor.canUndo}
            onClick={editor.undo}
          >
            <Undo2 />
          </IconButton>
        </Hint>
        <Hint
          text={EDITOR_KEYS.redo.label}
          keys={EDITOR_KEYS.redo.keys}
          side="bottom"
        >
          <IconButton
            label={EDITOR_KEYS.redo.label}
            className="size-8"
            disabled={!editor.canRedo}
            onClick={editor.redo}
          >
            <Redo2 />
          </IconButton>
        </Hint>
        <CloseButton
          label="Close the editor"
          className="ml-2 p-2"
          onClick={close}
        />
      </header>
      <div className="@container-size flex min-h-0 flex-1">
        <EditorRail editor={editor} />
        <TextureCanvas ref={texture} editor={editor} moving={moving} />
        <EditorSide editor={editor} />
      </div>
      <footer className="border-border flex h-16 shrink-0 items-center gap-2.5 border-t px-6">
        <Button
          variant="outline"
          className="h-8"
          onClick={() => onExport(painted())}
        >
          <Download />
          Save as PNG
        </Button>
        <span className="flex-1" />
        <Button
          variant="outline"
          className="h-8"
          disabled={busy}
          onClick={() => {
            void onKeep(painted()).then((kept) => {
              if (kept) editor.markSaved();
            });
          }}
        >
          Save to your skins
        </Button>
        <Blocked reason={blocked}>
          <Button
            className="h-8"
            disabled={busy}
            onClick={() => {
              void onWear(painted()).then(({ kept, worn }) => {
                if (kept) editor.markSaved();
                if (worn) onClose();
              });
            }}
          >
            Use this skin
          </Button>
        </Blocked>
      </footer>
      <ConfirmDialog
        open={leaving}
        title="Leave without saving?"
        description="What you painted since the last save is lost."
        confirmLabel="Leave"
        cancelLabel="Keep painting"
        tone="destructive"
        onClose={() => setLeaving(false)}
        onConfirm={onClose}
      />
    </ViewerShell>
  );
}

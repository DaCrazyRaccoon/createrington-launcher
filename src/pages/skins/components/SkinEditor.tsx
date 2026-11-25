import { useState, type KeyboardEvent } from "react";
import { Button } from "@createrington/ui";
import { Combine, Download, Redo2, Undo2 } from "lucide-react";
import { EDITOR_KEYS, editorActionOf } from "@/lib/skin-model/editorKeys";
import { imageOf, type SkinVariant } from "@/lib/skins";
import { isTypingIn } from "@/lib/viewerKeys";
import { Blocked } from "@/components/ui/blocked";
import { CloseButton } from "@/components/ui/close-button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { ViewerShell } from "@/components/viewer-shell/viewer-shell";
import { EditorBar } from "@/pages/skins/components/EditorBar";
import { EditorRail } from "@/pages/skins/components/EditorRail";
import { EditorSide } from "@/pages/skins/components/EditorSide";
import { ModelCanvas } from "@/pages/skins/components/ModelCanvas";
import { SkinName } from "@/pages/skins/components/SkinName";
import {
  TakePartDialog,
  type SkinGroup,
} from "@/pages/skins/components/TakePartDialog";
import { TextureCanvas } from "@/pages/skins/components/TextureCanvas";
import { useSkinEditor } from "@/pages/skins/hooks/use-skin-editor";
import type { Painted } from "@/pages/skins/hooks/use-skins";

const ZOOM_STEP = 1.5;

interface SkinEditorProps {
  name: string;
  start: Uint8ClampedArray;
  variant: SkinVariant;
  blocked: string | null;
  busy: boolean;
  sources: SkinGroup[];
  onKeep: (painted: Painted, name: string) => Promise<string | null>;
  onWear: (
    painted: Painted,
    name: string,
  ) => Promise<{ kept: string | null; worn: boolean }>;
  onExport: (painted: Painted, name: string) => void;
  onClose: () => void;
}

export function SkinEditor({
  name: startName,
  start,
  variant,
  blocked,
  busy,
  sources,
  onKeep,
  onWear,
  onExport,
  onClose,
}: SkinEditorProps) {
  const editor = useSkinEditor(start, variant);
  const [moving, setMoving] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [taking, setTaking] = useState(false);
  const [name, setName] = useState(startName);
  const [savedName, setSavedName] = useState(startName);
  const painted = (): Painted => ({
    image: imageOf(editor.image()),
    variant: editor.variant,
  });
  const sheet = <TextureCanvas editor={editor} moving={moving} />;
  const model = (
    <ModelCanvas
      editor={editor}
      moving={moving}
      large={editor.stage === "model"}
    />
  );

  function close() {
    if (editor.dirty || name !== savedName) setLeaving(true);
    else onClose();
  }

  function saved(keptAs: string | null) {
    if (keptAs === null) return;
    setName(keptAs);
    setSavedName(keptAs);
    editor.markSaved();
  }

  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (isTypingIn(event.target) || leaving || taking) return;
    if (event.key === "Alt") {
      if (editor.over) event.preventDefault();
      return;
    }
    if (event.key === " ") {
      const button =
        event.target instanceof HTMLButtonElement ? event.target : null;
      if (button && editor.over === null) return;
      button?.blur();
      event.preventDefault();
      setMoving(true);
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
    else if (action.act === "swap") {
      editor.swap();
      event.currentTarget.focus();
    } else if (action.act === "apart") editor.toggleApart();
    else if (action.act === "zoom-in") editor.zoomBy(ZOOM_STEP);
    else if (action.act === "zoom-out") editor.zoomBy(1 / ZOOM_STEP);
    else editor.frameAll();
  }

  function keyUp(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Alt" && editor.over) event.preventDefault();
    if (event.key !== " ") return;
    if (editor.over) event.preventDefault();
    setMoving(false);
  }

  return (
    <ViewerShell
      label="Skin editor"
      previous={null}
      next={null}
      onClose={close}
      layered={leaving || taking}
      onKeyDown={keyDown}
      onKeyUp={keyUp}
    >
      <header className="border-border flex h-13 shrink-0 items-center gap-1 border-b px-6">
        <h1 className="shrink-0 text-base font-semibold">Edit skin</h1>
        <div className="ml-4 flex min-w-0 flex-1">
          <SkinName
            name={name}
            className="text-muted-foreground focus:text-foreground text-[13px]"
            onRename={setName}
          />
        </div>
        <Button
          variant="outline"
          className="mr-1 h-7 px-2.5 text-[12.5px]"
          onClick={() => setTaking(true)}
        >
          <Combine />
          Take a part from a skin
        </Button>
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
        <div className="flex min-w-0 flex-1 flex-col">
          {editor.stage === "sheet" ? sheet : model}
          <EditorBar editor={editor} />
        </div>
        <EditorSide editor={editor}>
          {editor.stage === "sheet" ? model : sheet}
        </EditorSide>
      </div>
      <footer className="border-border flex h-16 shrink-0 items-center gap-2.5 border-t px-6">
        <Button
          variant="outline"
          className="h-8"
          onClick={() => onExport(painted(), name)}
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
            void onKeep(painted(), name).then(saved);
          }}
        >
          Save to your skins
        </Button>
        <Blocked reason={blocked}>
          <Button
            className="h-8"
            disabled={busy}
            onClick={() => {
              void onWear(painted(), name).then(({ kept, worn }) => {
                saved(kept);
                if (worn) onClose();
              });
            }}
          >
            Use this skin
          </Button>
        </Blocked>
      </footer>
      <TakePartDialog
        open={taking}
        editor={editor}
        groups={sources}
        onClose={() => setTaking(false)}
      />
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

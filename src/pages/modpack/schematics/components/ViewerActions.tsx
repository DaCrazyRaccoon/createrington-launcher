import { Camera, Check, CircleDot, RotateCcw, Sun } from "lucide-react";
import { Hint } from "@/components/ui/hint";
import { ViewerButton } from "@/pages/modpack/schematics/components/ViewerButton";

const VIEW_GROUP =
  "bg-background/85 ring-edge absolute top-2 right-2 flex h-8 items-center rounded-lg p-0.5 ring-1";
const RECORDING = "bg-destructive/15 text-destructive";

interface ViewerActionsProps {
  ready: boolean;
  lit: boolean;
  shot: boolean;
  recording: boolean;
  onLighting: () => void;
  onCapture: () => void;
  onRecord: () => void;
  onReset: () => void;
}

export function ViewerActions({
  ready,
  lit,
  shot,
  recording,
  onLighting,
  onCapture,
  onRecord,
  onReset,
}: ViewerActionsProps) {
  return (
    <div className={VIEW_GROUP}>
      <Hint text="Lighting" keys="L" side="bottom">
        <ViewerButton
          label="Lighting"
          pressed={lit}
          disabled={!ready}
          onClick={onLighting}
        >
          <Sun />
        </ViewerButton>
      </Hint>
      <Hint text="Capture" keys="C" side="bottom">
        <ViewerButton label="Capture" disabled={!ready} onClick={onCapture}>
          {shot ? <Check className="text-success" /> : <Camera />}
        </ViewerButton>
      </Hint>
      <Hint
        text={recording ? "Stop recording" : "Record a video"}
        side="bottom"
      >
        <ViewerButton
          label={recording ? "Stop recording" : "Record"}
          pressed={recording}
          className={recording ? RECORDING : undefined}
          disabled={!ready}
          onClick={onRecord}
        >
          <CircleDot />
        </ViewerButton>
      </Hint>
      <Hint text="Reset" keys="R" side="bottom">
        <ViewerButton label="Reset" disabled={!ready} onClick={onReset}>
          <RotateCcw />
        </ViewerButton>
      </Hint>
    </div>
  );
}

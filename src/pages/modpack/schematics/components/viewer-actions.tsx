import { Camera, Check, CircleDot, RotateCcw, Sun } from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { VIEWER_KEYS } from "@/lib/viewer-keys";
import { Hint } from "@/components/ui/hint";
import { ViewerButton } from "@/pages/modpack/schematics/components/viewer-button";

const { lighting: LIGHTING, capture: CAPTURE, reset: RESET } = VIEWER_KEYS;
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
  const recordLabel = recording ? t`Stop recording` : t`Record`;
  return (
    <div className={VIEW_GROUP}>
      <Hint text={i18n._(LIGHTING.label)} keys={LIGHTING.shown} side="bottom">
        <ViewerButton
          label={i18n._(LIGHTING.label)}
          pressed={lit}
          disabled={!ready}
          onClick={onLighting}
        >
          <Sun />
        </ViewerButton>
      </Hint>
      <Hint text={i18n._(CAPTURE.label)} keys={CAPTURE.shown} side="bottom">
        <ViewerButton
          label={i18n._(CAPTURE.label)}
          disabled={!ready}
          onClick={onCapture}
        >
          {shot ? <Check className="text-success" /> : <Camera />}
        </ViewerButton>
      </Hint>
      <Hint text={recordLabel} side="bottom">
        <ViewerButton
          label={recordLabel}
          pressed={recording}
          className={recording ? RECORDING : undefined}
          disabled={!ready}
          onClick={onRecord}
        >
          <CircleDot />
        </ViewerButton>
      </Hint>
      <Hint text={i18n._(RESET.label)} keys={RESET.shown} side="bottom">
        <ViewerButton
          label={i18n._(RESET.label)}
          disabled={!ready}
          onClick={onReset}
        >
          <RotateCcw />
        </ViewerButton>
      </Hint>
    </div>
  );
}

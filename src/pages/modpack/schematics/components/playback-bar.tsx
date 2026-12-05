import { useState, useSyncExternalStore } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import {
  Button,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Slider,
  Switch,
} from "@createrington/ui";
import { ChevronUp, Pause, Play, Repeat, Video } from "lucide-react";
import { numberLabel } from "@/lib/format";
import type { AnimationKind } from "@/lib/schematic/animation";
import { VIEWER_KEYS } from "@/lib/viewer-keys";
import { Hint } from "@/components/ui/hint";
import { ViewerButton } from "@/pages/modpack/schematics/components/viewer-button";
import type { Playback } from "@/pages/modpack/schematics/hooks/use-schematic-playback";

interface PlaybackBarProps {
  playback: Playback;
  disabled: boolean;
}

interface Choice {
  kind: AnimationKind;
  label: MessageDescriptor;
}

const BUILDS: Choice[] = [
  { kind: "layers", label: msg`By layer` },
  { kind: "cannon", label: msg`Schematicannon` },
  { kind: "material", label: msg`By material` },
  { kind: "ripple", label: msg`Ripple` },
  { kind: "scatter", label: msg`Scattered` },
];

const SHOWPIECES: Choice[] = [
  { kind: "apart", label: msg`Disassemble` },
  { kind: "exploded", label: msg`Exploded view` },
  { kind: "sun", label: msg`Sun cycle` },
];

const CHOICES = [...BUILDS, ...SHOWPIECES];
const TRACK_STEPS = 1000;

function PlaybackTrack({ playback, disabled }: PlaybackBarProps) {
  const progress = useSyncExternalStore(
    playback.onProgress,
    playback.progressNow,
  );

  return (
    <>
      <Slider
        aria-label={t`How far the animation is`}
        className="min-w-0 flex-1"
        min={0}
        max={TRACK_STEPS}
        step={1}
        value={[Math.round(progress * TRACK_STEPS)]}
        disabled={disabled}
        onValueChange={([at]) => {
          if (at !== undefined) playback.scrub(at / TRACK_STEPS);
        }}
      />
      <span className="w-22 shrink-0 text-right text-xs whitespace-nowrap tabular-nums">
        {playback.labelAt(progress)}
      </span>
    </>
  );
}

export function PlaybackBar({ playback, disabled }: PlaybackBarProps) {
  const chosen = CHOICES.find((choice) => choice.kind === playback.kind);
  const [choosing, setChoosing] = useState(false);
  const animation = chosen ? i18n._(chosen.label) : null;
  const speed = numberLabel(playback.speed);
  const playLabel = playback.playing ? t`Pause` : t`Play`;

  return (
    <div className="bg-background/85 absolute inset-x-3 bottom-3 flex h-10 items-center gap-2.5 ring-edge rounded-lg px-1.5 ring-1">
      <Hint text={playLabel} keys={VIEWER_KEYS.play.shown} side="top">
        <Button
          size="icon-sm"
          aria-label={playLabel}
          className="shrink-0"
          disabled={disabled}
          onClick={playback.toggle}
        >
          {playback.playing ? (
            <Pause className="fill-current" />
          ) : (
            <Play className="fill-current" />
          )}
        </Button>
      </Hint>
      <PlaybackTrack playback={playback} disabled={disabled} />
      <span className="bg-border h-4 w-px shrink-0" />
      <DropdownMenu open={choosing} onOpenChange={setChoosing}>
        <DropdownMenuTrigger asChild>
          <ViewerButton
            label={
              animation !== null ? t`Animation, ${animation}` : t`Animation`
            }
            selected={choosing}
            className="text-foreground px-2"
            disabled={disabled}
          >
            {animation}
            <ChevronUp className="text-muted-foreground" />
          </ViewerButton>
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="end" className="w-60">
          <DropdownMenuRadioGroup
            value={playback.kind}
            onValueChange={(next) => playback.choose(next as AnimationKind)}
          >
            <DropdownMenuLabel className="text-muted-foreground text-xs">
              {t({
                message: "Build",
                comment: "Heading of the animations that build the schematic",
              })}
            </DropdownMenuLabel>
            {BUILDS.map(({ kind, label }) => (
              <DropdownMenuRadioItem key={kind} value={kind}>
                {i18n._(label)}
              </DropdownMenuRadioItem>
            ))}
            <DropdownMenuSeparator />
            {SHOWPIECES.map(({ kind, label }) => (
              <DropdownMenuRadioItem key={kind} value={kind}>
                {i18n._(label)}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuItem
            onSelect={(event) => {
              event.preventDefault();
              playback.toggleCinematic();
            }}
          >
            <Video />
            <span className="flex-1">{t`Cinematic camera`}</span>
            <Switch
              checked={playback.cinematic}
              tabIndex={-1}
              aria-hidden
              className="pointer-events-none"
            />
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Hint text={t`Speed`} side="top">
        <ViewerButton
          label={t`Speed ${speed}x`}
          className="text-foreground w-10 tabular-nums"
          disabled={disabled}
          onClick={playback.nextSpeed}
        >
          {t({ message: `${speed}x`, comment: "Playback speed, as in 2x" })}
        </ViewerButton>
      </Hint>
      <Hint text={t`Loop`} side="top">
        <ViewerButton
          label={t`Loop`}
          pressed={playback.loop}
          disabled={disabled}
          onClick={playback.toggleLoop}
        >
          <Repeat />
        </ViewerButton>
      </Hint>
    </div>
  );
}

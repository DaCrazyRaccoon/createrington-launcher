import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { Button, DropdownMenuItem } from "@createrington/ui";
import { Download, ExternalLink, Play, Square } from "lucide-react";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { BANNED_HINT, PLAYING_HINT } from "@/lib/main-action";
import { Hint } from "@/components/ui/hint";

interface RunButtonProps {
  entry: LibraryEntry;
  gameRunning: boolean;
  labelled?: boolean;
  onRun: () => void;
  onStop: () => void;
}

const DISABLED = "aria-disabled:opacity-60 aria-disabled:grayscale-50";

function actionIcon(entry: LibraryEntry) {
  if (entry.playing) return <Square />;
  if (entry.refusal === "apply") return <ExternalLink />;
  return entry.action === "play" ? <Play /> : <Download />;
}

function runBlocked(entry: LibraryEntry, gameRunning: boolean) {
  const blocked = gameRunning && entry.action === "play" && !entry.busy;
  const banned = entry.refusal === "banned";
  return {
    blocked,
    banned,
    disabled:
      blocked || banned || !entry.known || (entry.busy && !entry.playing),
  };
}

export function RunMenuItem({
  entry,
  gameRunning,
  onRun,
  onStop,
}: Omit<RunButtonProps, "labelled">) {
  const { disabled } = runBlocked(entry, gameRunning);
  return (
    <DropdownMenuItem
      variant={entry.playing ? "destructive" : "default"}
      disabled={disabled}
      onSelect={entry.playing ? onStop : onRun}
    >
      {actionIcon(entry)}
      {entry.label}
    </DropdownMenuItem>
  );
}

export function RunButton({
  entry,
  gameRunning,
  labelled = false,
  onRun,
  onStop,
}: RunButtonProps) {
  const { blocked, banned, disabled } = runBlocked(entry, gameRunning);
  const action = entry.label;
  const name = entry.name;

  return (
    <Hint
      text={i18n._(blocked ? PLAYING_HINT : BANNED_HINT)}
      side="top"
      when={() => blocked || banned}
    >
      <Button
        variant={entry.playing || labelled ? "default" : "outline"}
        tone={entry.playing ? "destructive" : undefined}
        size={labelled ? "default" : "icon-sm"}
        aria-label={
          labelled
            ? undefined
            : t({
                message: `${action} ${name}`,
                comment:
                  "Name of an icon button: its action (Play, Install, Stop) and the instance",
              })
        }
        aria-disabled={disabled || undefined}
        className={DISABLED}
        onClick={disabled ? undefined : entry.playing ? onStop : onRun}
      >
        {actionIcon(entry)}
        {labelled && entry.label}
      </Button>
    </Hint>
  );
}

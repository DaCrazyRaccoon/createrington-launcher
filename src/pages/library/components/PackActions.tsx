import { Button } from "@createrington/ui";
import { Download, ExternalLink, Play, Square } from "lucide-react";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { BANNED_HINT } from "@/lib/mainAction";
import { Hint } from "@/components/ui/hint";

interface RunButtonProps {
  entry: LibraryEntry;
  gameRunning: boolean;
  labelled?: boolean;
  onRun: () => void;
  onStop: () => void;
}

const PLAYING_HINT = "The game is running";
const DISABLED = "aria-disabled:opacity-60 aria-disabled:grayscale-50";

function actionIcon(entry: LibraryEntry) {
  if (entry.playing) return <Square />;
  if (entry.door === "apply") return <ExternalLink />;
  return entry.action === "play" ? <Play /> : <Download />;
}

export function RunButton({
  entry,
  gameRunning,
  labelled = false,
  onRun,
  onStop,
}: RunButtonProps) {
  const blocked = gameRunning && entry.action === "play" && !entry.busy;
  const banned = entry.door === "banned";
  const disabled =
    blocked || banned || !entry.known || (entry.busy && !entry.playing);

  return (
    <Hint
      text={blocked ? PLAYING_HINT : BANNED_HINT}
      side="top"
      when={() => blocked || banned}
    >
      <Button
        variant={
          entry.playing ? "destructive" : labelled ? "default" : "outline"
        }
        size={labelled ? "default" : "icon-sm"}
        aria-label={labelled ? undefined : `${entry.label} ${entry.name}`}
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

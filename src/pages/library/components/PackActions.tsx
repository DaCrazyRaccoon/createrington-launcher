import { Button } from "@createrington/ui";
import { Download, Play, Square } from "lucide-react";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { Hint } from "@/components/ui/hint";

interface RunButtonProps {
  entry: LibraryEntry;
  gameRunning: boolean;
  labelled?: boolean;
  onRun: () => void;
  onStop: () => void;
}

interface InstallButtonProps {
  name: string;
  creating: boolean;
  onInstall: () => void;
}

const PLAYING_HINT = "The game is running";
const DISABLED = "aria-disabled:opacity-60 aria-disabled:grayscale-50";

function actionIcon(entry: LibraryEntry) {
  if (entry.playing) return <Square />;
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
  const disabled = blocked || !entry.known || (entry.busy && !entry.playing);

  return (
    <Hint text={PLAYING_HINT} side="top" when={() => blocked}>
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

export function InstallButton({
  name,
  creating,
  onInstall,
}: InstallButtonProps) {
  return (
    <Button
      variant="outline"
      size="icon-sm"
      aria-label={`Install ${name}`}
      aria-disabled={creating || undefined}
      className={DISABLED}
      onClick={creating ? undefined : onInstall}
    >
      <Download />
    </Button>
  );
}

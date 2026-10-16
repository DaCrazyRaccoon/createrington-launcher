import { Button, Progress } from "@createrington/ui";
import { Download, Play, Square } from "lucide-react";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { InstanceIcon } from "@/components/instance-icon";
import { StatusDot } from "@/components/status-dot";
import { Hint } from "@/components/ui/hint";

interface LibraryCardProps {
  entry: LibraryEntry;
  gameRunning: boolean;
  onOpen: () => void;
  onRun: () => void;
  onStop: () => void;
}

const PLAYING_HINT = "The game is running";

function actionIcon(entry: LibraryEntry) {
  if (entry.playing) return <Square />;
  return entry.action === "play" ? <Play /> : <Download />;
}

export function LibraryCard({
  entry,
  gameRunning,
  onOpen,
  onRun,
  onStop,
}: LibraryCardProps) {
  const blocked = gameRunning && entry.action === "play" && !entry.busy;
  const disabled = blocked || (entry.busy && !entry.playing);

  return (
    <div className="group relative min-w-0">
      <button
        type="button"
        aria-label={`Open ${entry.name}`}
        className="absolute inset-0 z-10 rounded-md"
        onClick={onOpen}
      />
      <div className="relative aspect-square overflow-hidden rounded-md outline-2 -outline-offset-2 outline-transparent transition-[outline-color] group-hover:outline-white/35 group-has-[:focus-visible]:outline-white/35">
        <InstanceIcon modpack={entry.modpack} className="size-full" />
        {entry.known && entry.progress === null && (
          <Hint text={PLAYING_HINT} side="top" when={() => blocked}>
            <span className="absolute inset-x-2.5 bottom-3.5 z-20 flex flex-col opacity-0 transition-opacity group-hover:opacity-100 focus-within:opacity-100">
              <Button
                size="sm"
                variant={entry.playing ? "destructive" : "default"}
                aria-label={`${entry.label} ${entry.name}`}
                aria-disabled={disabled || undefined}
                className="mb-1 aria-disabled:opacity-60 aria-disabled:grayscale-50"
                onClick={disabled ? undefined : entry.playing ? onStop : onRun}
              >
                {actionIcon(entry)}
                {entry.label}
              </Button>
            </span>
          </Hint>
        )}
      </div>
      <div className="px-0.5 pt-2 leading-tight">
        <p className="truncate text-sm font-semibold">{entry.name}</p>
        <p className="text-muted-foreground mt-0.5 h-4 truncate text-xs">
          {entry.game}
        </p>
        <div className="text-muted-foreground mt-1 flex h-4 items-center gap-1.5 text-xs tabular-nums">
          {entry.progress === null ? (
            <>
              <StatusDot tone={entry.tone} />
              <span className="truncate">{entry.summary}</span>
            </>
          ) : (
            <>
              <Progress value={entry.progress} className="h-1 flex-1" />
              <span className="text-foreground/85 w-8 shrink-0 text-right">
                {entry.progress}%
              </span>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

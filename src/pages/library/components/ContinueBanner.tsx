import { Button } from "@createrington/ui";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { PackStatus } from "@/pages/library/components/PackStatus";
import { RunButton } from "@/pages/library/components/PackActions";

interface ContinueBannerProps {
  entry: LibraryEntry;
  played: string;
  gameRunning: boolean;
  onOpen: () => void;
  onRun: () => void;
  onStop: () => void;
}

export function ContinueBanner({
  entry,
  played,
  gameRunning,
  onOpen,
  onRun,
  onStop,
}: ContinueBannerProps) {
  const line = entry.game ? `${entry.summary} · ${entry.game}` : entry.summary;

  return (
    <div className="border-border relative mx-6 mt-5 mb-1 h-49 overflow-hidden rounded-lg border">
      <img
        src={entry.modpack.picture}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full object-cover object-[center_45%]"
      />
      <div className="from-card via-card/72 absolute inset-0 bg-linear-to-r from-6% via-38% to-transparent to-72%" />
      <div className="relative flex h-full flex-col items-start justify-center gap-3.5 px-7">
        <span className="text-muted-foreground text-xs">
          Continue playing · {played}
        </span>
        <img
          src={entry.modpack.wordmark}
          alt={entry.name}
          draggable={false}
          className="h-12 w-auto"
        />
        <PackStatus
          tone={entry.tone}
          text={line}
          progress={entry.progress}
          highlight={entry.action === "update" && !entry.busy}
          className="w-64"
        />
        <div className="flex gap-2">
          <RunButton
            entry={entry}
            gameRunning={gameRunning}
            labelled
            onRun={onRun}
            onStop={onStop}
          />
          <Button variant="outline" onClick={onOpen}>
            Open
          </Button>
        </div>
      </div>
    </div>
  );
}

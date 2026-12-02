import { Button } from "@createrington/ui";
import { t } from "@lingui/core/macro";
import { pictureOf } from "@/lib/modpack";
import { useDarkTheme } from "@/hooks/use-dark-theme";
import { InstanceIcon } from "@/components/instance-icon";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { PackStatus } from "@/pages/library/components/pack-status";
import { RunButton } from "@/pages/library/components/pack-actions";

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
  const summary = entry.summary;
  const game = entry.game;
  const line = game ? t`${summary} · ${game}` : summary;
  const dark = useDarkTheme();

  return (
    <div className="border-border relative mx-6 mt-5 mb-1 h-49 overflow-hidden rounded-lg border">
      <img
        src={pictureOf(entry.modpack, dark)}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full object-cover object-[center_45%]"
      />
      <div className="from-card via-card/72 absolute inset-0 bg-linear-to-r from-6% via-38% to-transparent to-72%" />
      <div className="relative flex h-full flex-col items-start justify-center gap-3.5 px-7">
        <span className="text-muted-foreground text-xs">
          {t`Continue playing · ${played}`}
        </span>
        {entry.modpack.branded ? (
          <img
            src={entry.modpack.wordmark}
            alt={entry.name}
            draggable={false}
            className="h-12 w-auto"
          />
        ) : (
          <div className="flex h-12 max-w-96 min-w-0 items-center gap-3">
            <InstanceIcon
              modpack={entry.modpack}
              className="size-12 rounded-lg"
            />
            <span className="truncate text-2xl font-semibold">
              {entry.name}
            </span>
          </div>
        )}
        <PackStatus
          tone={entry.tone}
          text={line}
          progress={entry.progress}
          highlight={entry.behind && !entry.busy}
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
            {t({ message: "Open", comment: "Button: opens the instance" })}
          </Button>
        </div>
      </div>
    </div>
  );
}

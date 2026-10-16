import { Button, cn } from "@createrington/ui";
import { Download } from "lucide-react";
import type { FeaturedEntry } from "@/pages/library/hooks/use-library";
import { gameLine } from "@/lib/library";
import { modpackOf, modpackOfOffer } from "@/lib/modpack";
import { InstanceIcon } from "@/components/instance-icon";
import { StatusDot } from "@/components/status-dot";

interface FeaturedTileProps {
  pack: FeaturedEntry;
  creating: boolean;
  failure: string | null;
  onInstall: () => void;
  onOpen: (id: string) => void;
}

export function FeaturedTile({
  pack,
  creating,
  failure,
  onInstall,
  onOpen,
}: FeaturedTileProps) {
  const instance = pack.instance;
  const modpack = instance
    ? modpackOf(instance)
    : modpackOfOffer(pack.name, pack.iconUrl);
  const game = pack.entry?.game ?? gameLine(pack.game);
  const state = instance
    ? (pack.entry?.summary ?? "Installed")
    : "Not installed";
  const line = game ? `${state} · ${game}` : state;

  return (
    <div className="group relative flex min-w-0 items-center gap-4 rounded-md p-3 transition-colors hover:bg-white/4">
      {instance && (
        <button
          type="button"
          tabIndex={-1}
          aria-hidden
          className="absolute inset-0 z-10 rounded-md"
          onClick={() => onOpen(instance.id)}
        />
      )}
      <InstanceIcon modpack={modpack} className="size-22 rounded-md" />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <p className="truncate text-[15px] leading-5 font-semibold">
          {pack.name}
        </p>
        <p className="text-muted-foreground line-clamp-2 h-9 text-[13px] leading-[18px]">
          {pack.summary}
        </p>
        <div className="text-muted-foreground flex h-4 items-center gap-1.5 text-xs tabular-nums">
          <StatusDot
            tone={pack.entry?.tone ?? (instance ? "ready" : "missing")}
          />
          <span className={cn("truncate", failure && "text-destructive")}>
            {failure ?? line}
          </span>
        </div>
      </div>
      <div className="relative z-20 flex w-28 shrink-0 justify-end">
        {instance ? (
          <Button
            variant="outline"
            size="sm"
            aria-label={`Open ${pack.name}`}
            className="mb-1"
            onClick={() => onOpen(instance.id)}
          >
            Open
          </Button>
        ) : (
          <Button
            size="sm"
            aria-label={`Install ${pack.name}`}
            aria-disabled={creating || undefined}
            className="mb-1 aria-disabled:opacity-60 aria-disabled:grayscale-50"
            onClick={creating ? undefined : onInstall}
          >
            <Download />
            Install
          </Button>
        )}
      </div>
    </div>
  );
}

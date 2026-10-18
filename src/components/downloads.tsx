import { useEffect, useRef, useState } from "react";
import {
  Button,
  cn,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Progress,
} from "@createrington/ui";
import { ChevronRight, Download } from "lucide-react";
import type { Downloads as DownloadsView } from "@/hooks/use-downloads";
import { detailOf } from "@/lib/downloads";
import { megabytes, percent } from "@/lib/mainAction";
import { DownloadIcon, StatusBadge } from "@/components/download-tiles";
import { Hint } from "@/components/ui/hint";

interface DownloadsProps {
  downloads: DownloadsView;
  packIcon: string;
  onShowAll: () => void;
}

const RECENT_ENTRIES = 3;

export function Downloads({ downloads, packIcon, onShowAll }: DownloadsProps) {
  const first = downloads.active.find((item) => !item.queued) ?? null;
  const progress = first?.progress ?? null;
  const done = progress ? percent(progress) : 0;
  const recent = downloads.history.slice(0, RECENT_ENTRIES);
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const working = first !== null;

  useEffect(() => {
    if (!open) return;
    const closeOnBarPress = (event: PointerEvent) => {
      const pressed = event.target;
      if (!(pressed instanceof Element)) return;
      if (trigger.current?.contains(pressed)) return;
      if (panel.current?.contains(pressed)) return;
      if (pressed.closest("[data-title-bar]")) setOpen(false);
    };
    document.addEventListener("pointerdown", closeOnBarPress, true);
    return () => {
      document.removeEventListener("pointerdown", closeOnBarPress, true);
    };
  }, [open]);

  const [meter, setMeter] = useState({ run: 0, working: false, done: 0 });
  if (working !== meter.working || (working && done !== meter.done)) {
    setMeter({
      run: working && !meter.working ? meter.run + 1 : meter.run,
      working,
      done: working ? done : meter.done,
    });
  }

  function showAll() {
    setOpen(false);
    onShowAll();
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <Hint text="Downloads" side="bottom" when={() => !open}>
        <PopoverTrigger asChild>
          <button
            ref={trigger}
            type="button"
            aria-label={progress ? `Downloads, ${done}%` : "Downloads"}
            className={cn(
              "text-muted-foreground hover:text-foreground flex h-7 items-center rounded-md px-[7px] hover:bg-white/8 [&_svg]:size-3.5",
              open && "bg-secondary text-foreground hover:bg-secondary",
            )}
          >
            <span
              aria-hidden
              className={cn(
                "flex items-center justify-end gap-1.5 overflow-hidden pr-1.5 transition-[width,padding,opacity] duration-200 ease-out motion-reduce:transition-none",
                working ? "w-20 opacity-100" : "w-0 pr-0 opacity-0",
              )}
            >
              <Progress
                key={meter.run}
                value={meter.done}
                className="h-1 w-9 shrink-0"
              />
              <span className="text-foreground/85 w-8 shrink-0 text-right tabular-nums">
                {meter.done}%
              </span>
            </span>
            <Download />
          </button>
        </PopoverTrigger>
      </Hint>
      <PopoverContent
        ref={panel}
        data-title-bar
        aria-label="Downloads"
        align="end"
        sideOffset={6}
        collisionPadding={8}
        className="bg-card flex w-90 flex-col gap-1 rounded-lg p-2 text-sm"
      >
        <p className="px-1.5 pt-0.5 font-semibold">Downloads</p>
        <div className="flex h-25 flex-col justify-center gap-2 px-1.5">
          {first ? (
            <>
              <div className="group/art flex h-9 items-center gap-2.5">
                <DownloadIcon
                  kind={first.kind}
                  iconUrl={first.iconUrl}
                  packIcon={packIcon}
                  className="size-8"
                />
                <div className="min-w-0 flex-1 leading-tight">
                  <p className="truncate font-semibold">{first.name}</p>
                  <p className="text-muted-foreground truncate text-xs">
                    {first.detail}
                  </p>
                </div>
                {first.cancellable && (
                  <Button
                    variant="outline"
                    size="sm"
                    className="mb-1"
                    onClick={() => downloads.cancel(first.instance)}
                  >
                    Cancel
                  </Button>
                )}
              </div>
              <div className="flex justify-between gap-3 text-xs">
                <span>{first.progress.label}</span>
                {first.progress.total > 0 && (
                  <span className="text-muted-foreground whitespace-nowrap tabular-nums">
                    {megabytes(first.progress.done)} of{" "}
                    {megabytes(first.progress.total)} MB
                  </span>
                )}
              </div>
              <Progress value={done} />
            </>
          ) : (
            <p className="text-muted-foreground text-center">
              Nothing is downloading
            </p>
          )}
        </div>
        <div aria-hidden className="bg-border -mx-2 h-px" />
        <ul className="flex h-31 flex-col gap-0.5">
          {recent.map((entry) => (
            <li
              key={entry.id}
              className="group/art flex h-10 shrink-0 items-center gap-2.5 px-1.5"
            >
              <DownloadIcon
                kind={entry.kind}
                iconUrl={entry.iconUrl}
                packIcon={packIcon}
              />
              <div className="min-w-0 flex-1 leading-tight">
                <p className="truncate text-[13px] font-medium">{entry.name}</p>
                <p className="text-muted-foreground truncate text-xs">
                  {detailOf(entry)}
                </p>
              </div>
              <StatusBadge status={entry.status} />
            </li>
          ))}
          {recent.length === 0 && (
            <li className="text-muted-foreground m-auto">No downloads yet</li>
          )}
        </ul>
        <div aria-hidden className="bg-border -mx-2 h-px" />
        <button
          type="button"
          className="flex h-8 w-full items-center justify-center gap-1 rounded-md text-[13px] font-medium hover:bg-white/8 [&_svg]:size-3.5"
          onClick={showAll}
        >
          Show all downloads
          <ChevronRight className="text-muted-foreground" />
        </button>
      </PopoverContent>
    </Popover>
  );
}

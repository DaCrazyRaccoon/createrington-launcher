import { t } from "@lingui/core/macro";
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
import { detailOf, downloadsLabel } from "@/lib/downloads";
import { percentLabel } from "@/lib/format";
import { percent, progressFigures } from "@/lib/main-action";
import { DownloadIcon, StatusBadge } from "@/components/download-tiles";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { Row } from "@/components/ui/row";

interface DownloadsProps {
  downloads: DownloadsView;
  onShowAll: () => void;
}

const RECENT_ENTRIES = 3;

export function Downloads({ downloads, onShowAll }: DownloadsProps) {
  const first = downloads.active.find((item) => !item.queued) ?? null;
  const progress = first?.progress ?? null;
  const done = progress ? percent(progress) : 0;
  const figures = progress ? progressFigures(progress) : null;
  const recent = downloads.history.slice(0, RECENT_ENTRIES);
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const working = first !== null;

  // The popover closes on the click after a press, and a press on the title bar starts the native
  // window drag, so that click never comes.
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
      <Hint text={t`Downloads`} side="bottom" when={() => !open}>
        <PopoverTrigger asChild>
          <IconButton
            ref={trigger}
            label={downloadsLabel(downloads.active)}
            selected={open}
            className="h-7 px-[7px] [&_svg]:size-3.5"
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
                {percentLabel(meter.done / 100)}
              </span>
            </span>
            <Download />
          </IconButton>
        </PopoverTrigger>
      </Hint>
      <PopoverContent
        ref={panel}
        data-title-bar
        aria-label={t`Downloads`}
        align="end"
        sideOffset={6}
        collisionPadding={8}
        className="bg-card flex w-90 flex-col gap-1 rounded-lg p-2 text-sm"
      >
        <p className="px-1.5 pt-0.5 font-semibold">{t`Downloads`}</p>
        <div className="flex h-25 flex-col justify-center gap-2 px-1.5">
          {first ? (
            <>
              <div className="group/art flex h-9 items-center gap-2.5">
                <DownloadIcon
                  kind={first.kind}
                  iconUrl={first.iconUrl}
                  className="size-8"
                />
                <div className="min-w-0 flex-1 leading-tight">
                  <p className="keep-descenders truncate font-semibold">
                    {first.name}
                  </p>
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
                    {t`Cancel`}
                  </Button>
                )}
              </div>
              <div className="flex justify-between gap-3 text-xs">
                <span>{first.progress.label}</span>
                {figures && (
                  <span className="text-muted-foreground whitespace-nowrap tabular-nums">
                    {figures}
                  </span>
                )}
              </div>
              <Progress value={done} />
            </>
          ) : (
            <p className="text-muted-foreground text-center">
              {t`No active downloads`}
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
              <DownloadIcon kind={entry.kind} iconUrl={entry.iconUrl} />
              <div className="min-w-0 flex-1 leading-tight">
                <p className="keep-descenders truncate text-[13px] font-medium">
                  {entry.name}
                </p>
                <p className="text-muted-foreground truncate text-xs">
                  {detailOf(entry)}
                </p>
              </div>
              <StatusBadge status={entry.status} />
            </li>
          ))}
          {recent.length === 0 && (
            <li className="text-muted-foreground m-auto">
              {t`No downloads yet`}
            </li>
          )}
        </ul>
        <div aria-hidden className="bg-border -mx-2 h-px" />
        <Row
          className="h-8 w-full justify-center gap-1 text-[13px] font-medium [&_svg]:size-3.5"
          onClick={showAll}
        >
          {t`All downloads`}
          <ChevronRight className="text-muted-foreground" />
        </Row>
      </PopoverContent>
    </Popover>
  );
}

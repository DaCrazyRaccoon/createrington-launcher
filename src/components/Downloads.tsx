import { useEffect, useRef, useState } from "react";
import {
  Button,
  cn,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Progress,
} from "@createrington/ui";
import { Download } from "lucide-react";
import type { MainAction } from "../hooks/use-main-action";
import { megabytes, percent } from "../lib/mainAction";
import type { Modpack } from "../lib/modpack";
import { Hint } from "./Hint";

interface DownloadsProps {
  modpack: Modpack;
  action: MainAction;
}

export function Downloads({ modpack, action }: DownloadsProps) {
  const progress = action.working ? action.progress : null;
  const done = progress ? percent(progress) : 0;
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const working = progress !== null;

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
          {progress ? (
            <>
              <div className="flex h-9 items-center gap-2.5">
                <img
                  src={modpack.icon}
                  alt=""
                  draggable={false}
                  className="size-8 shrink-0"
                />
                <div className="min-w-0 flex-1 leading-tight">
                  <p className="truncate font-semibold">{modpack.name}</p>
                  <p className="text-muted-foreground text-xs">
                    {action.label}
                  </p>
                </div>
                {action.cancellable && (
                  <Button
                    variant="outline"
                    size="sm"
                    className="mb-1"
                    onClick={action.cancel}
                  >
                    Cancel
                  </Button>
                )}
              </div>
              <div className="flex justify-between gap-3 text-xs">
                <span>{progress.label}</span>
                {progress.total > 0 && (
                  <span className="text-muted-foreground whitespace-nowrap tabular-nums">
                    {megabytes(progress.done)} of {megabytes(progress.total)} MB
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
      </PopoverContent>
    </Popover>
  );
}

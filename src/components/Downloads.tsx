import {
  Button,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Progress,
} from "@createrington/ui";
import { Download } from "lucide-react";
import type { MainAction } from "../hooks/use-main-action";
import { megabytes, percent } from "../lib/mainAction";
import type { Modpack } from "../lib/modpack";

interface DownloadsProps {
  modpack: Modpack;
  action: MainAction;
}

export function Downloads({ modpack, action }: DownloadsProps) {
  const progress = action.working ? action.progress : null;
  const done = progress ? percent(progress) : 0;

  return (
    <Popover>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label={progress ? `Downloads, ${done}%` : undefined}
          className="text-muted-foreground hover:text-foreground data-[state=open]:bg-secondary data-[state=open]:text-foreground data-[state=open]:hover:bg-secondary flex h-7 items-center gap-1.5 rounded-md px-2 hover:bg-white/8 [&_svg]:size-3.5"
        >
          <Download />
          <span className="flex w-18 items-center gap-1.5">
            {progress ? (
              <>
                <Progress value={done} className="h-1 flex-1" />
                <span className="text-foreground/85 w-8 text-right tabular-nums">
                  {done}%
                </span>
              </>
            ) : (
              "Downloads"
            )}
          </span>
        </button>
      </PopoverTrigger>
      <PopoverContent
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

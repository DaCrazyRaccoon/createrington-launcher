import { useState, type ReactNode } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@createrington/ui";
import { FolderOpen, Share2, Trash2, Wrench } from "lucide-react";
import type { LogShare } from "../hooks/use-log-share";
import type { MainAction } from "../hooks/use-main-action";
import type { Memory } from "../hooks/use-memory";
import type { LauncherInfo } from "../lib/launcher";
import { openLogFolder } from "../lib/logs";
import type { Modpack } from "../lib/modpack";
import { keepOpenOnTitleBar } from "../lib/titleBar";
import { LogShareResult } from "./LogShareResult";

const MB_PER_GB = 1024;

interface SettingsSheetProps {
  open: boolean;
  modpack: Modpack;
  action: MainAction;
  memory: Memory;
  share: LogShare;
  info: LauncherInfo | null;
  onOpenChange: (open: boolean) => void;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="border-border flex flex-col gap-3 border-t pt-4">
      <h3 className="text-muted-foreground text-xs font-semibold tracking-wider uppercase">
        {title}
      </h3>
      {children}
    </section>
  );
}

export function SettingsSheet({
  open,
  modpack,
  action,
  memory,
  share,
  info,
  onOpenChange,
}: SettingsSheetProps) {
  const setting = memory.setting;
  const sharing = share.state.status === "sharing";
  const [confirmingRemoval, setConfirmingRemoval] = useState(false);

  function handleRepair() {
    onOpenChange(false);
    action.repair();
  }

  function handleRemove() {
    onOpenChange(false);
    action.remove();
  }

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent
        className="top-9 bottom-0 h-auto gap-4 overflow-y-auto px-6 pb-6 text-sm"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <SheetHeader className="px-0 pb-0">
          <SheetTitle>Settings</SheetTitle>
          <SheetDescription className="sr-only">
            Settings of the modpack and of the launcher
          </SheetDescription>
        </SheetHeader>

        <Section title={modpack.name}>
          {setting && (
            <label className="flex items-center justify-between gap-3 font-medium">
              Memory
              <span className="flex items-center gap-2.5 font-normal">
                <input
                  type="range"
                  className="accent-primary w-32"
                  min={setting.minMb}
                  max={setting.maxMb}
                  step={setting.stepMb}
                  value={setting.memoryMb}
                  disabled={action.playing}
                  onChange={(event) => memory.move(Number(event.target.value))}
                  onPointerUp={(event) =>
                    memory.choose(Number(event.currentTarget.value))
                  }
                  onKeyUp={(event) =>
                    memory.choose(Number(event.currentTarget.value))
                  }
                />
                <span className="w-12 text-right tabular-nums">
                  {setting.memoryMb / MB_PER_GB} GB
                </span>
              </span>
            </label>
          )}
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="font-medium">Repair</p>
              <p className="text-muted-foreground max-w-50 text-xs">
                Checks every game file and downloads the damaged ones again
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={action.busy}
              onClick={handleRepair}
            >
              <Wrench />
              Repair
            </Button>
          </div>
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="font-medium">Game log</p>
              <p className="text-muted-foreground max-w-50 text-xs">
                Uploads the log of your last game to mclo.gs, where anyone with
                the link can read it
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={sharing}
              onClick={share.share}
            >
              <Share2 />
              {sharing ? "Sharing" : "Share log"}
            </Button>
          </div>
          <LogShareResult state={share.state} />
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="font-medium">Remove</p>
              <p className="text-muted-foreground max-w-50 text-xs">
                Deletes the modpack with your worlds and settings
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              disabled={action.busy}
              onClick={() => setConfirmingRemoval(true)}
            >
              <Trash2 />
              Remove
            </Button>
          </div>
        </Section>

        <Section title="Launcher">
          <div>
            <Button
              variant="outline"
              size="sm"
              className="mb-1"
              onClick={() => openLogFolder().catch(() => undefined)}
            >
              <FolderOpen />
              Open log folder
            </Button>
          </div>
          <p className="text-muted-foreground text-xs">
            {info
              ? `v${info.version} · ${info.channel} · ${info.apiBaseUrl}`
              : "Not running inside the launcher shell"}
          </p>
        </Section>

        <AlertDialog
          open={confirmingRemoval}
          onOpenChange={setConfirmingRemoval}
        >
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>Remove {modpack.name}?</AlertDialogTitle>
              <AlertDialogDescription>
                This deletes the game folder of the modpack for good: its mods,
                your worlds, settings, screenshots and maps. Java and Minecraft
                stay installed.
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction variant="destructive" onClick={handleRemove}>
                Remove
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </SheetContent>
    </Sheet>
  );
}

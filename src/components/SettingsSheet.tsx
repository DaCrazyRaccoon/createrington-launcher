import {
  Button,
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import type { LauncherInfo } from "../lib/launcher";
import { openLogFolder } from "../lib/logs";
import { keepOpenOnTitleBar } from "../lib/titleBar";

interface SettingsSheetProps {
  open: boolean;
  info: LauncherInfo | null;
  onOpenChange: (open: boolean) => void;
}

export function SettingsSheet({
  open,
  info,
  onOpenChange,
}: SettingsSheetProps) {
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent
        className="top-9 bottom-0 h-auto gap-4 overflow-y-auto px-6 pb-6 text-sm"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <SheetHeader className="px-0 pb-0">
          <SheetTitle>Settings</SheetTitle>
          <SheetDescription className="sr-only">
            Settings of the launcher
          </SheetDescription>
        </SheetHeader>

        <section className="border-border flex flex-col gap-3 border-t pt-4">
          <h3 className="text-muted-foreground text-xs font-semibold tracking-wider uppercase">
            Launcher
          </h3>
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
        </section>
      </SheetContent>
    </Sheet>
  );
}

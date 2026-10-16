import { useState } from "react";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import type { Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
import type { ServerRow } from "@/lib/servers";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { ContentIcon } from "@/components/content-tiles";
import { DialogContent } from "@/components/ui/dialog";

interface JoinServerDialogProps {
  server: ServerRow | null;
  instances: Instance[];
  onPick: (instance: string, server: string) => void;
  onClose: () => void;
}

export function JoinServerDialog({
  server,
  instances,
  onPick,
  onClose,
}: JoinServerDialogProps) {
  const [last, setLast] = useState(server);
  if (server && server !== last) setLast(server);
  const shown = server ?? last;
  if (!shown) return null;

  const choices = shown.instances
    .map((id) => instances.find((instance) => instance.id === id))
    .filter((instance): instance is Instance => instance !== undefined);

  return (
    <Dialog open={server !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="text-sm" onInteractOutside={keepOpenOnTitleBar}>
        <DialogHeader className="pr-6">
          <DialogTitle>Join {shown.name}</DialogTitle>
          <DialogDescription>
            This server is in several modpacks. Choose the one to start.
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-col gap-1.5">
          {choices.map((instance) => {
            const modpack = modpackOf(instance);
            return (
              <Button
                key={instance.id}
                variant="outline"
                className="h-12 justify-start gap-3 px-3"
                onClick={() => onPick(instance.id, shown.key)}
              >
                <ContentIcon
                  sources={[modpack.icon, modpack.fallbackIcon]}
                  className="size-8"
                />
                <span className="truncate">{instance.name}</span>
              </Button>
            );
          })}
        </div>
      </DialogContent>
    </Dialog>
  );
}

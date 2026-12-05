import { t } from "@lingui/core/macro";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import type { Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
import type { ServerRow } from "@/lib/servers";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { ContentIcon } from "@/components/content-tiles";
import { DialogContent } from "@/components/ui/dialog";

export type ServerPick = "join" | "shortcut";

interface JoinServerDialogProps {
  server: ServerRow | null;
  purpose: ServerPick;
  instances: Instance[];
  onPick: (instance: string, server: string) => void;
  onClose: () => void;
}

function copyOf(
  purpose: ServerPick,
  server: string,
): { title: string; description: string } {
  switch (purpose) {
    case "join":
      return {
        title: t`Join ${server}`,
        description: t`Select the instance to start.`,
      };
    case "shortcut":
      return {
        title: t`Create shortcut to ${server}`,
        description: t`Select the instance the shortcut starts.`,
      };
  }
}

export function JoinServerDialog({
  server,
  purpose,
  instances,
  onPick,
  onClose,
}: JoinServerDialogProps) {
  const shown = useLastShown(server);
  if (!shown) return null;

  const copy = copyOf(purpose, shown.name);
  const choices = shown.instances
    .map((id) => instances.find((instance) => instance.id === id))
    .filter((instance): instance is Instance => instance !== undefined);

  return (
    <Dialog open={server !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="text-sm" onInteractOutside={keepOpenOnTitleBar}>
        <DialogHeader className="pr-6">
          <DialogTitle>{copy.title}</DialogTitle>
          <DialogDescription>{copy.description}</DialogDescription>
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

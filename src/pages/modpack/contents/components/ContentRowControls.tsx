import { t } from "@lingui/core/macro";
import {
  Button,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Switch,
} from "@createrington/ui";
import { Download, Ellipsis, Trash2 } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import {
  displayName,
  updateLabel,
  type ContentRow,
  type ContentUpdateRow,
} from "@/lib/contents";

interface ContentRowControlsProps {
  item: ContentRow;
  enabled: boolean;
  update: ContentUpdateRow | undefined;
  blocked: boolean;
  onSwitch: ContentActions["switchOn"];
  onUpdate: ContentActions["update"];
  onDelete: ContentActions["askDelete"];
}

export function ContentRowControls({
  item,
  enabled,
  update,
  blocked,
  onSwitch,
  onUpdate,
  onDelete,
}: ContentRowControlsProps) {
  const name = displayName(item);
  const version = update ? updateLabel(update, item.name) : "";

  return (
    <span className="inline-flex items-center gap-2">
      <Switch
        checked={enabled}
        disabled={blocked}
        className="disabled:cursor-default"
        aria-label={t`${name} enabled`}
        onCheckedChange={(on) => onSwitch(item, on)}
      />
      <span className="flex w-9.5 justify-center">
        {update ? (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <IconButton
                label={t`Actions for ${name}`}
                className="size-8"
                disabled={blocked}
              >
                <Ellipsis />
              </IconButton>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="min-w-44">
              <DropdownMenuItem onSelect={() => onUpdate(item, update)}>
                <Download />
                {t`Update to ${version}`}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                variant="destructive"
                onSelect={() => onDelete(item)}
              >
                <Trash2 />
                {t`Delete`}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        ) : (
          <Button
            variant="outline"
            tone="destructive"
            size="sm"
            aria-label={t`Delete ${name}`}
            disabled={blocked}
            onClick={() => onDelete(item)}
          >
            <Trash2 />
          </Button>
        )}
      </span>
    </span>
  );
}

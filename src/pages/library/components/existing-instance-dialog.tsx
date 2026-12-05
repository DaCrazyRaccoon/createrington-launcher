import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import {
  existingLine,
  REPLACE_NOTE,
  type FoundInstance,
} from "@/lib/importing";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Select } from "@/components/ui/select";

const NONE = "";

interface ExistingInstanceDialogProps {
  found: FoundInstance | null;
  onClose: () => void;
  onCopy: () => void;
  onReplace: (instance: string) => void;
}

export function ExistingInstanceDialog({
  found,
  onClose,
  onCopy,
  onReplace,
}: ExistingInstanceDialogProps) {
  const shown = useLastShown(found);
  const [picked, setPicked] = useState(NONE);
  const existing = shown?.existing ?? [];
  const only = existing.length === 1 ? existing[0] : null;
  const replaced = only?.id ?? picked;

  return (
    <AlertDialog
      open={found !== null}
      onOpenChange={(next) => {
        if (next) return;
        setPicked(NONE);
        onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t`Modpack already in library`}</AlertDialogTitle>
          <AlertDialogDescription>
            {shown ? existingLine(shown) : ""} {i18n._(REPLACE_NOTE)}
          </AlertDialogDescription>
        </AlertDialogHeader>
        {existing.length > 1 && (
          <Select value={picked} onValueChange={setPicked}>
            <SelectTrigger
              aria-label={t`Instance to replace`}
              className="w-full"
            >
              <SelectValue placeholder={t`Select an instance`} />
            </SelectTrigger>
            <SelectContent>
              {existing.map((instance) => (
                <SelectItem key={instance.id} value={instance.id}>
                  {instance.folder}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>{t`Cancel`}</AlertDialogCancel>
          <AlertDialogAction
            tone="destructive"
            disabled={replaced === NONE}
            onClick={() => onReplace(replaced)}
          >
            {t({
              message: "Replace",
              comment: "Button: replaces the existing instance with the import",
            })}
          </AlertDialogAction>
          <AlertDialogAction onClick={onCopy}>{t`New copy`}</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

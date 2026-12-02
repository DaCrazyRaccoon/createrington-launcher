import { t } from "@lingui/core/macro";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";

export interface StopTarget {
  id: string;
  name: string;
}

interface StopGameDialogProps {
  target: StopTarget | null;
  onClose: () => void;
  onConfirm: (id: string) => void;
}

export function StopGameDialog({
  target,
  onClose,
  onConfirm,
}: StopGameDialogProps) {
  const name = target?.name ?? "";

  return (
    <ConfirmDialog
      open={target !== null}
      title={t`Stop ${name}?`}
      description={t`The game closes immediately. Progress since the last autosave will be lost.`}
      confirmLabel={t({
        message: "Stop",
        comment: "Button: stops the running game",
      })}
      tone="destructive"
      onClose={onClose}
      onConfirm={() => {
        if (target) onConfirm(target.id);
      }}
    />
  );
}

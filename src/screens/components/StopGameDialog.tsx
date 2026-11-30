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
  return (
    <ConfirmDialog
      open={target !== null}
      title={`Stop ${target?.name}?`}
      description="The game closes immediately. Progress since the last autosave will be lost."
      confirmLabel="Stop"
      tone="destructive"
      onClose={onClose}
      onConfirm={() => {
        if (target) onConfirm(target.id);
      }}
    />
  );
}

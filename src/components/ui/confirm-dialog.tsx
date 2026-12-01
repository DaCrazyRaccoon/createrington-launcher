import type { ComponentProps, ReactNode } from "react";
import { t } from "@lingui/core/macro";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { AlertDialogContent } from "@/components/ui/dialog";

interface ConfirmDialogProps {
  open: boolean;
  title: ReactNode;
  description: ReactNode;
  confirmLabel: string;
  cancelLabel?: string;
  tone?: ComponentProps<typeof AlertDialogAction>["tone"];
  children?: ReactNode;
  onClose: () => void;
  onConfirm: () => void;
}

export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel,
  cancelLabel = t`Cancel`,
  tone,
  children,
  onClose,
  onConfirm,
}: ConfirmDialogProps) {
  const shown = {
    title: useLastShown(title, open),
    description: useLastShown(description, open),
    confirmLabel: useLastShown(confirmLabel, open),
    cancelLabel: useLastShown(cancelLabel, open),
    tone: useLastShown(tone, open),
    children: useLastShown(children, open),
  };

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{shown.title}</AlertDialogTitle>
          <AlertDialogDescription>{shown.description}</AlertDialogDescription>
        </AlertDialogHeader>
        {shown.children}
        <AlertDialogFooter>
          <AlertDialogCancel>{shown.cancelLabel}</AlertDialogCancel>
          <AlertDialogAction tone={shown.tone} onClick={onConfirm}>
            {shown.confirmLabel}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

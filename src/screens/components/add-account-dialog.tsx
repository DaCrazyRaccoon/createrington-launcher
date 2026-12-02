import { t } from "@lingui/core/macro";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Spinner,
} from "@createrington/ui";
import { useSignInStep } from "@/screens/hooks/use-sign-in-step";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Muted } from "@/components/ui/muted";

interface AddAccountDialogProps {
  open: boolean;
  onCancel: () => void;
}

export function AddAccountDialog({ open, onCancel }: AddAccountDialogProps) {
  const step = useSignInStep(open);

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onCancel();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t`Add account`}</AlertDialogTitle>
          <AlertDialogDescription>
            {t`Continue in your browser with the Microsoft account you want to add.`}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Muted>
          <Spinner className="size-4 shrink-0" />
          {step ? t`Signing in` : t`Waiting for browser`}
        </Muted>
        <AlertDialogFooter>
          <AlertDialogCancel>{t`Cancel`}</AlertDialogCancel>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

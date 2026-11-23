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

const BROWSER_HINT =
  "Finish signing in in your browser, with the Microsoft account you want to add.";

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
          <AlertDialogTitle>Add an account</AlertDialogTitle>
          <AlertDialogDescription>{BROWSER_HINT}</AlertDialogDescription>
        </AlertDialogHeader>
        <Muted>
          <Spinner className="size-4 shrink-0" />
          {step ? "Signing in" : "Waiting for the browser"}
        </Muted>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

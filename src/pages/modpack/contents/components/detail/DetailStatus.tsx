import { Button } from "@createrington/ui";
import { Check, LoaderCircle } from "lucide-react";
import { DialogNotice } from "@/components/ui/dialog";
import { Muted } from "@/components/ui/muted";
import { Notice } from "@/components/ui/notice";

export function Installed({ children }: { children: string }) {
  return (
    <Muted>
      <Check className="text-success size-3.5" />
      {children}
    </Muted>
  );
}

export function Installing() {
  return (
    <Muted>
      <LoaderCircle className="size-3.5 animate-spin" />
      Installing
    </Muted>
  );
}

export function FailureStrip({
  failure,
  onDismiss,
}: {
  failure: string | null;
  onDismiss: () => void;
}) {
  if (!failure) return null;
  return (
    <DialogNotice>
      <Notice title={failure}>
        <Button variant="outline" size="sm" onClick={onDismiss}>
          Dismiss
        </Button>
      </Notice>
    </DialogNotice>
  );
}

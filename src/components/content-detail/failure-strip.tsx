import { Button } from "@createrington/ui";
import { DialogNotice } from "@/components/ui/dialog";
import { Notice } from "@/components/ui/notice";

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

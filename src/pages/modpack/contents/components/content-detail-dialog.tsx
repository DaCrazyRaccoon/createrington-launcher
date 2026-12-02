import { useMemo } from "react";
import { Dialog } from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import {
  detailProjectOf,
  detailsOfInstance,
  type ContentFile,
  type ContentRow,
} from "@/lib/contents";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { ContentDetail } from "@/components/content-detail/content-detail";
import { DialogContent } from "@/components/ui/dialog";

interface ContentDetailDialogProps {
  instance: string;
  item: ContentRow | null;
  blocked: boolean;
  readOnly: boolean;
  installing: boolean;
  failure: string | null;
  refreshKey: unknown;
  onInstall: (item: ContentRow, file: ContentFile) => void;
  onDismissFailure: () => void;
  onClose: () => void;
}

export function ContentDetailDialog({
  instance,
  item,
  blocked,
  readOnly,
  installing,
  failure,
  refreshKey,
  onInstall,
  onDismissFailure,
  onClose,
}: ContentDetailDialogProps) {
  const shown = useLastShown(item);
  const project = shown ? detailProjectOf(shown) : null;
  const asked = useMemo(() => detailsOfInstance(instance), [instance]);

  return (
    <Dialog
      open={item !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        size="large"
        className="text-sm"
        onInteractOutside={keepOpenOnTitleBar}
      >
        {shown && project && (
          <ContentDetail
            key={`${project.source}:${project.id}`}
            asked={asked}
            project={project}
            blocked={blocked}
            readOnly={readOnly}
            installing={installing}
            failure={failure}
            refreshKey={refreshKey}
            onInstall={(file) => onInstall(shown, file)}
            onDismissFailure={onDismissFailure}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

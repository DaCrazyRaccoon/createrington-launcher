import { useMemo, useState } from "react";
import { Dialog } from "@createrington/ui";
import {
  detailProjectOf,
  detailsOfInstance,
  type ContentFile,
  type ContentRow,
} from "@/lib/contents";
import type { ReleaseLevel } from "@/lib/settings";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { ContentDetail } from "@/pages/modpack/contents/components/ContentDetail";
import { DialogContent } from "@/components/ui/dialog";

interface ContentDetailDialogProps {
  instance: string;
  item: ContentRow | null;
  blocked: boolean;
  readOnly: boolean;
  installing: boolean;
  failure: string | null;
  refreshKey: unknown;
  releases: ReleaseLevel;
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
  releases,
  onInstall,
  onDismissFailure,
  onClose,
}: ContentDetailDialogProps) {
  const [last, setLast] = useState(item);
  if (item && item !== last) setLast(item);
  const shown = item ?? last;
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
            releases={releases}
            onInstall={(file) => onInstall(shown, file)}
            onDismissFailure={onDismissFailure}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

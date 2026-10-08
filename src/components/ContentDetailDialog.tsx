import { useState } from "react";
import { Dialog, DialogContent } from "@createrington/ui";
import {
  detailProjectOf,
  type ContentFile,
  type ContentItem,
} from "../lib/contents";
import { keepOpenOnTitleBar } from "../lib/titleBar";
import { DIALOG_FRAME } from "./content-dialog";
import { ContentDetail } from "./ContentDetail";

interface ContentDetailDialogProps {
  instance: string;
  item: ContentItem | null;
  blocked: boolean;
  installing: boolean;
  refreshKey: unknown;
  onInstall: (item: ContentItem, file: ContentFile) => void;
  onClose: () => void;
}

export function ContentDetailDialog({
  instance,
  item,
  blocked,
  installing,
  refreshKey,
  onInstall,
  onClose,
}: ContentDetailDialogProps) {
  const [last, setLast] = useState(item);
  if (item && item !== last) setLast(item);
  const shown = item ?? last;
  const project = shown ? detailProjectOf(shown) : null;

  return (
    <Dialog
      open={item !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        className={DIALOG_FRAME}
        onInteractOutside={keepOpenOnTitleBar}
        onOpenAutoFocus={(event) => event.preventDefault()}
      >
        {shown && project && (
          <ContentDetail
            key={`${project.source}:${project.id}`}
            instance={instance}
            project={project}
            blocked={blocked}
            installing={installing}
            refreshKey={refreshKey}
            onInstall={(file) => onInstall(shown, file)}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

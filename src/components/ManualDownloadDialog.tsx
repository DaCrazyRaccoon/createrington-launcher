import { useState, type ReactNode } from "react";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import { ExternalLink, FolderOpen } from "lucide-react";
import {
  openContentFolder,
  SITE_LABELS,
  type ContentFile,
  type ContentPlan,
} from "../lib/contents";
import { openPage } from "../lib/links";
import { keepOpenOnTitleBar } from "../lib/titleBar";
import { PlannedFile } from "./content-tiles";
import { DialogContent } from "./dialog";

interface ManualDownloadDialogProps {
  instance: string;
  plan: ContentPlan | null;
  blocked: boolean;
  onInstallElsewhere?: (file: ContentFile) => void;
  onClose: () => void;
}

const STEP_BUTTON = "min-w-33";

function fileNameOf(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

function Step({
  number,
  children,
  action,
}: {
  number: number;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <li className="grid min-h-9 grid-cols-[1.375rem_minmax(0,1fr)_auto] items-center gap-x-3">
      <span
        aria-hidden="true"
        className="border-border text-muted-foreground flex size-[22px] items-center justify-center rounded-full border text-xs font-semibold tabular-nums"
      >
        {number}
      </span>
      <span className="min-w-0">{children}</span>
      {action}
    </li>
  );
}

export function ManualDownloadDialog({
  instance,
  plan,
  blocked,
  onInstallElsewhere,
  onClose,
}: ManualDownloadDialogProps) {
  const [last, setLast] = useState(plan);
  if (plan && plan !== last) setLast(plan);
  const shown = plan ?? last;
  if (!shown) return null;

  const { file, project, folder, replaces } = shown;
  const site = SITE_LABELS[file.source];
  const twin = onInstallElsewhere ? shown.elsewhere : null;

  return (
    <Dialog
      open={plan !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent className="text-sm" onInteractOutside={keepOpenOnTitleBar}>
        <DialogHeader className="pr-6">
          <DialogTitle>Cannot download from {site}</DialogTitle>
          <DialogDescription>
            The author of {project.name} does not allow third-party launchers to
            download this file.
          </DialogDescription>
        </DialogHeader>
        <PlannedFile project={project} file={file} />
        {twin && (
          <div className="flex items-center gap-2.5 rounded-lg border border-[#1bd96a]/35 bg-[#1bd96a]/8 px-3 py-2.5 text-[13px]">
            <span
              aria-hidden="true"
              className="size-2 shrink-0 rounded-full bg-[#1bd96a]"
            />
            <p className="min-w-0 flex-1">
              The same file is available on {SITE_LABELS[twin.source]}.
            </p>
            <Button
              size="sm"
              disabled={blocked}
              onClick={() => onInstallElsewhere?.(twin)}
            >
              Install from {SITE_LABELS[twin.source]}
            </Button>
          </div>
        )}
        <div className="flex flex-col gap-2.5">
          {twin && (
            <p className="text-muted-foreground text-[13px]">
              Or download it manually:
            </p>
          )}
          <ol className="flex flex-col gap-2.5">
            <Step
              number={1}
              action={
                <Button
                  variant="outline"
                  size="sm"
                  className={STEP_BUTTON}
                  onClick={() => openPage(file.pageUrl)}
                >
                  <ExternalLink />
                  Open page
                </Button>
              }
            >
              Download the file from its {site} page
            </Step>
            <Step
              number={2}
              action={
                <Button
                  variant="outline"
                  size="sm"
                  className={STEP_BUTTON}
                  onClick={() => {
                    openContentFolder(instance, folder).catch(() => undefined);
                  }}
                >
                  <FolderOpen />
                  Open folder
                </Button>
              }
            >
              Move it to the {folder} folder of this modpack
            </Step>
            {replaces && (
              <Step number={3}>
                Delete the old file,{" "}
                <span className="break-all">{fileNameOf(replaces)}</span>
              </Step>
            )}
          </ol>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

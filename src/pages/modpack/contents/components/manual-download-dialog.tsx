import type { ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { Trans } from "@lingui/react/macro";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import { ExternalLink, FolderOpen } from "lucide-react";
import { useLastShown } from "@/hooks/use-last-shown";
import {
  openContentFolder,
  replacedFileOf,
  siteLabel,
  type ContentFile,
  type ContentPlan,
} from "@/lib/contents";
import { openPage } from "@/components/open-page";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { showFailure } from "@/components/toasts/show";
import { PlannedFile, SiteNote } from "@/components/content-tiles";
import { DialogContent } from "@/components/ui/dialog";

interface ManualDownloadDialogProps {
  instance: string;
  plan: ContentPlan | null;
  blocked: boolean;
  onInstallElsewhere?: (file: ContentFile) => void;
  onClose: () => void;
}

const STEP_BUTTON = "min-w-33";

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
  const shown = useLastShown(plan);
  if (!shown) return null;

  const { file, project, folder } = shown;
  const replaced = replacedFileOf(shown);
  const site = siteLabel(file.source);
  const twin = onInstallElsewhere ? shown.elsewhere : null;
  const twinSite = twin ? siteLabel(twin.source) : "";
  const name = project.name;

  return (
    <Dialog
      open={plan !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent className="text-sm" onInteractOutside={keepOpenOnTitleBar}>
        <DialogHeader className="pr-6">
          <DialogTitle>{t`Manual download`}</DialogTitle>
          <DialogDescription>
            {t`The author of ${name} has disabled third-party downloads for this file.`}
          </DialogDescription>
        </DialogHeader>
        <PlannedFile project={project} file={file} />
        {twin && (
          <SiteNote site={twin.source}>
            <p className="min-w-0 flex-1">{t`Also available on ${twinSite}.`}</p>
            <Button
              size="sm"
              disabled={blocked}
              onClick={() => onInstallElsewhere?.(twin)}
            >
              {t`Install from ${twinSite}`}
            </Button>
          </SiteNote>
        )}
        <div className="flex flex-col gap-2.5">
          {twin && (
            <p className="text-muted-foreground text-[13px]">
              {t`Or download it manually:`}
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
                  {t`Open page`}
                </Button>
              }
            >
              {t`Download the file from ${site}`}
            </Step>
            <Step
              number={2}
              action={
                <Button
                  variant="outline"
                  size="sm"
                  className={STEP_BUTTON}
                  onClick={() => {
                    openContentFolder(instance, folder).catch(showFailure);
                  }}
                >
                  <FolderOpen />
                  {t({
                    message: "Files",
                    comment: "Button: opens the instance's folder",
                  })}
                </Button>
              }
            >
              {t`Move it to the ${folder} folder`}
            </Step>
            {replaced && (
              <Step number={3}>
                <Trans>
                  Delete the old file,{" "}
                  <span className="break-all">{replaced}</span>
                </Trans>
              </Step>
            )}
          </ol>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t`Close`}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

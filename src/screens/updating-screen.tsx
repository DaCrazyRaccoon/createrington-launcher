import { t } from "@lingui/core/macro";
import { Button, cn } from "@createrington/ui";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import { updateShare, updateStage } from "@/lib/announce";
import type { LauncherInfo } from "@/lib/launcher";
import {
  isDownloaded,
  updatePercent,
  updateProgressLine,
  type UpdateDownload,
} from "@/lib/update";
import { Gate } from "@/screens/gate";
import { ProgressBar } from "@/screens/components/loading-bar";

interface UpdatingScreenProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
  version: string;
  progress: UpdateDownload | null;
}

export function UpdatingScreen({
  info,
  update,
  version,
  progress,
}: UpdatingScreenProps) {
  useProgressAnnouncement(updateStage(progress), updateShare(progress));
  const stoppable = !isDownloaded(progress);

  return (
    <Gate info={info} update={update} loading>
      <h1 className="text-xl font-semibold">{t`Updating to ${version}`}</h1>
      <ProgressBar
        percent={updatePercent(progress)}
        line={updateProgressLine(progress)}
      />
      <Button
        variant="outline"
        size="sm"
        tabIndex={stoppable ? 0 : -1}
        aria-hidden={!stoppable}
        className={cn("mb-1", !stoppable && "invisible")}
        onClick={update.stop}
      >
        {t`Update later`}
      </Button>
    </Gate>
  );
}

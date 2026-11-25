import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import { updateShare, updateStage } from "@/lib/announce";
import type { LauncherInfo } from "@/lib/launcher";
import {
  updatePercent,
  updateProgressLine,
  type UpdateDownload,
} from "@/lib/update";
import { Gate } from "@/screens/Gate";
import { ProgressBar } from "@/screens/components/LoadingBar";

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

  return (
    <Gate info={info} update={update} loading>
      <h1 className="text-xl font-semibold">Updating to {version}</h1>
      <ProgressBar
        percent={updatePercent(progress)}
        line={updateProgressLine(progress)}
      />
    </Gate>
  );
}

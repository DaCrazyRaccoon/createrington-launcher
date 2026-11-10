import type {
  AvailableUpdate,
  LauncherUpdate,
} from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import { updateShare, updateStage } from "@/lib/announce";
import type { LauncherInfo } from "@/lib/launcher";
import { updatePercent, updateProgressLine } from "@/lib/update";
import { Gate } from "@/screens/Gate";
import { ProgressBar } from "@/screens/components/LoadingBar";

interface UpdatingScreenProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
  available: AvailableUpdate;
}

export function UpdatingScreen({
  info,
  update,
  available,
}: UpdatingScreenProps) {
  useProgressAnnouncement(
    updateStage(available.progress),
    updateShare(available.progress),
  );

  return (
    <Gate info={info} update={update} loading>
      <h1 className="text-xl font-semibold">Updating to {available.version}</h1>
      <ProgressBar
        percent={updatePercent(available.progress)}
        line={updateProgressLine(available.progress)}
      />
    </Gate>
  );
}

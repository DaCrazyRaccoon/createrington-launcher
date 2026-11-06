import type {
  AvailableUpdate,
  LauncherUpdate,
} from "@/hooks/use-launcher-update";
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

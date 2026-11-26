import { useState } from "react";
import { Button } from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { Failure } from "@/lib/failure";
import type { LauncherInfo } from "@/lib/launcher";
import { showFailure } from "@/components/toasts/show";
import { openDataFolder } from "@/lib/troubleshooting";
import { Gate } from "@/screens/Gate";

interface InstancesFailedScreenProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
  failure: Failure;
  onRetry: () => Promise<void>;
}

export function InstancesFailedScreen({
  info,
  update,
  failure,
  onRetry,
}: InstancesFailedScreenProps) {
  const [retrying, setRetrying] = useState(false);

  const retry = () => {
    setRetrying(true);
    void onRetry().finally(() => setRetrying(false));
  };

  return (
    <Gate info={info} update={update} loading={false}>
      <h1 className="text-xl font-semibold">Instances unavailable</h1>
      <p role="alert" className="text-destructive text-[15px] leading-relaxed">
        {failure.message}
      </p>
      <div className="flex w-full flex-col gap-2">
        <Button
          className="h-12 w-full text-base"
          disabled={retrying}
          onClick={retry}
        >
          {retrying ? "Trying again" : "Try again"}
        </Button>
        <Button
          variant="outline"
          size="sm"
          className="self-start"
          onClick={() => openDataFolder().catch(showFailure)}
        >
          <FolderOpen />
          Open the data folder
        </Button>
      </div>
    </Gate>
  );
}

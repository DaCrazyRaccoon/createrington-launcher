import { Button } from "@createrington/ui";
import type {
  AvailableUpdate,
  LauncherUpdate,
} from "@/hooks/use-launcher-update";
import type { LauncherInfo } from "@/lib/launcher";
import { megabytes } from "@/lib/mainAction";
import { closeWindow } from "@/lib/window";
import { Gate } from "@/screens/Gate";

const REQUIRED_HINT =
  "This version of the launcher is no longer supported. Update it to continue.";
const CHECKING_LABEL = "Looking for the update";
const NOT_FOUND_HINT =
  "The update could not be found. Check your connection and try again.";
const MANUAL_HINT =
  "This launcher cannot replace itself. Install the downloaded package over it, then open it again.";

interface RequiredUpdateScreenProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
}

function progressLine(available: AvailableUpdate): string {
  const { progress } = available;
  if (!progress) return "Starting the download";
  if (progress.total === null) return `${megabytes(progress.downloaded)} MB`;
  if (progress.downloaded >= progress.total) return "Installing the update";
  return `${megabytes(progress.downloaded)} of ${megabytes(progress.total)} MB`;
}

export function RequiredUpdateScreen({
  info,
  update,
}: RequiredUpdateScreenProps) {
  const { available, checking } = update;
  const detail = available?.installing
    ? progressLine(available)
    : (available?.error ??
      (available?.downloadUrl
        ? MANUAL_HINT
        : checking || available
          ? ""
          : NOT_FOUND_HINT));
  const failed = detail === available?.error || detail === NOT_FOUND_HINT;

  return (
    <Gate info={info} update={update} loading={false}>
      <h1 className="text-xl font-semibold">Update required</h1>
      <p className="text-foreground/85 text-[15px] leading-relaxed">
        {REQUIRED_HINT}
      </p>
      <div className="flex w-full flex-col gap-1.5">
        {available ? (
          <Button
            className="h-12 w-full text-base"
            disabled={available.installing}
            onClick={update.install}
          >
            {available.installing
              ? "Updating"
              : available.downloadUrl
                ? `Download ${available.version}`
                : `Update to ${available.version}`}
          </Button>
        ) : (
          <Button
            className="h-12 w-full text-base"
            disabled={checking}
            onClick={update.recheck}
          >
            {checking ? CHECKING_LABEL : "Try again"}
          </Button>
        )}
        <p
          className={
            failed
              ? "text-destructive line-clamp-2 min-h-8 text-xs"
              : "text-muted-foreground line-clamp-2 min-h-8 text-xs"
          }
        >
          {detail}
        </p>
      </div>
      <Button
        variant="outline"
        size="sm"
        className="mb-1"
        onClick={() => closeWindow().catch(() => undefined)}
      >
        Close the launcher
      </Button>
    </Gate>
  );
}

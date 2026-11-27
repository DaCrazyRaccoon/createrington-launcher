import { Button, cn } from "@createrington/ui";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useProgressAnnouncement } from "@/hooks/use-progress-announcement";
import { updateShare, updateStage } from "@/lib/announce";
import type { LauncherInfo } from "@/lib/launcher";
import {
  failureOf,
  isDownloadOffered,
  isInstalling,
  isSaving,
  progressOf,
  savedLine,
  updateProgressLine,
} from "@/lib/update";
import { closeWindow } from "@/lib/window";
import { Gate } from "@/screens/Gate";

const REQUIRED_HINT =
  "This version of the launcher is no longer supported. Update it to continue.";
const CHECKING_LABEL = "Looking for the update";
const NOT_FOUND_HINT =
  "The update could not be found. Check your connection and try again.";
const DOWNLOAD_LABEL = "Download the installer";
const MANUAL_HINT =
  "This launcher cannot replace itself. Install the downloaded package over it, then open it again.";

interface RequiredUpdateScreenProps {
  info: LauncherInfo | null;
  update: LauncherUpdate;
}

export function RequiredUpdateScreen({
  info,
  update,
}: RequiredUpdateScreenProps) {
  const { available, checking } = update;
  const installing = isInstalling(available);
  const saving = isSaving(available);
  const busy = installing || saving;
  const progress = progressOf(available);
  const failure = failureOf(available);
  const notFound = available === null && !checking;
  const stuck = failure !== null && !available?.manual;
  const downloadable = stuck && isDownloadOffered(available);
  const hint = available?.manual ? MANUAL_HINT : notFound ? NOT_FOUND_HINT : "";
  const detail = busy
    ? updateProgressLine(progress, saving)
    : (failure ?? savedLine(available) ?? hint);
  const failed = failure !== null || notFound;
  useProgressAnnouncement(
    busy ? updateStage(progress, saving) : null,
    busy ? updateShare(progress) : null,
  );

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
            disabled={busy}
            onClick={update.install}
          >
            {installing
              ? "Updating"
              : saving
                ? "Downloading"
                : available.manual
                  ? `Download ${available.version}`
                  : stuck
                    ? "Try again"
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
          aria-live={busy ? "off" : "polite"}
          className={
            failed
              ? "text-destructive line-clamp-2 min-h-8 text-xs"
              : "text-muted-foreground line-clamp-2 min-h-8 text-xs break-words"
          }
        >
          {detail}
        </p>
        <button
          type="button"
          tabIndex={downloadable ? 0 : -1}
          aria-hidden={!downloadable}
          className={cn(
            "text-muted-foreground hover:text-foreground h-5 self-start text-xs underline underline-offset-2",
            !downloadable && "invisible",
          )}
          onClick={update.download}
        >
          {DOWNLOAD_LABEL}
        </button>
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
